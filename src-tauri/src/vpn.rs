//! Жизненный цикл соединения: запуск ядра, kill switch, переподключение.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use vpn_core::engine::{Engine, EngineEvent};
use vpn_core::killswitch::{self, KillSwitchParams};
use vpn_core::model::{AppState, Server, Settings, Subscription};
use vpn_core::singbox::{self, RuntimeOpts};
use vpn_core::store::Store;

use crate::sys;

const MAX_LOG_LINES: usize = 400;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(25);
const RECONNECT_DELAYS: [u64; 3] = [2, 5, 10];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Disconnected,
    Connecting,
    Connected,
    /// Соединение оборвалось, пробуем восстановить (kill switch держит блокировку).
    Reconnecting,
    /// Восстановить не удалось; kill switch продолжает блокировать трафик.
    Blocked,
}

struct Inner {
    app_state: AppState,
    phase: Phase,
    error: Option<String>,
    engine: Option<Engine>,
    generation: u64,
    ever_connected: bool,
    attempts: usize,
    clash: Option<(u16, String)>,
    connected_at: Option<Instant>,
    connected_unix: Option<u64>,
    logs: VecDeque<String>,
}

pub struct Vpn {
    inner: Mutex<Inner>,
    /// Все операции с брандмауэром выполняются строго по одной.
    fw_lock: Mutex<()>,
    store: Store,
    data_dir: PathBuf,
    resource_dir: PathBuf,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub phase: Phase,
    pub error: Option<String>,
    pub connected_at: Option<u64>,
    pub servers: Vec<Server>,
    pub subscriptions: Vec<Subscription>,
    pub selected: Option<String>,
    pub settings: Settings,
    pub killswitch_engaged: bool,
    pub core_present: bool,
    pub is_windows: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Traffic {
    pub upload_total: u64,
    pub download_total: u64,
    pub uptime_secs: u64,
}

fn now_unix() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

impl Vpn {
    pub fn new(data_dir: PathBuf, resource_dir: PathBuf) -> Arc<Self> {
        let store = Store::new(data_dir.join("state.json"));
        let app_state = store.load();
        Arc::new(Vpn {
            fw_lock: Mutex::new(()),
            inner: Mutex::new(Inner {
                app_state,
                phase: Phase::Disconnected,
                error: None,
                engine: None,
                generation: 0,
                ever_connected: false,
                attempts: 0,
                clash: None,
                connected_at: None,
                connected_unix: None,
                logs: VecDeque::new(),
            }),
            store,
            data_dir,
            resource_dir,
        })
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn persist(&self, g: &Inner) {
        if let Err(e) = self.store.save(&g.app_state) {
            eprintln!("не удалось сохранить состояние: {e}");
        }
    }

    fn persist_checked(&self, g: &Inner) -> Result<(), String> {
        self.store
            .save(&g.app_state)
            .map_err(|e| format!("не удалось сохранить состояние: {e}"))
    }

    // ---------- состояние для интерфейса ----------

    pub fn core_path(&self) -> Option<PathBuf> {
        let name = sys::core_binary_name();
        let candidates = [
            self.resource_dir.join("resources").join(name),
            self.resource_dir.join(name),
            self.data_dir.join("core").join(name),
        ];
        candidates
            .into_iter()
            .find(|p| p.is_file())
            .map(|p| PathBuf::from(killswitch::clean_windows_path(&p.to_string_lossy())))
    }

    pub fn snapshot(&self) -> Snapshot {
        let core_present = self.core_path().is_some();
        let g = self.lock();
        Snapshot {
            phase: g.phase,
            error: g.error.clone(),
            connected_at: g.connected_unix,
            servers: g.app_state.servers.clone(),
            subscriptions: g.app_state.subscriptions.clone(),
            selected: g.app_state.selected.clone(),
            settings: g.app_state.settings.clone(),
            killswitch_engaged: g.app_state.killswitch_engaged,
            core_present,
            is_windows: cfg!(windows),
        }
    }

    pub fn emit(&self, app: &AppHandle) {
        let _ = app.emit("vpn://snapshot", self.snapshot());
    }

    pub fn logs(&self) -> Vec<String> {
        self.lock().logs.iter().cloned().collect()
    }

    /// Изменение данных (серверы, подписки, настройки) с сохранением на диск.
    pub fn mutate<R>(&self, app: &AppHandle, f: impl FnOnce(&mut AppState) -> R) -> R {
        let r = {
            let mut g = self.lock();
            let r = f(&mut g.app_state);
            self.persist(&g);
            r
        };
        self.emit(app);
        r
    }

    pub fn read<R>(&self, f: impl FnOnce(&AppState) -> R) -> R {
        f(&self.lock().app_state)
    }

    pub fn traffic_endpoint(&self) -> Option<(u16, String, Duration)> {
        let g = self.lock();
        let (port, secret) = g.clash.clone()?;
        if g.phase != Phase::Connected {
            return None;
        }
        Some((port, secret, g.connected_at?.elapsed()))
    }

    // ---------- подключение ----------

    pub fn connect(self: &Arc<Self>, app: &AppHandle) -> Result<(), String> {
        let (server, settings, gen) = {
            let mut g = self.lock();
            if matches!(g.phase, Phase::Connecting | Phase::Connected | Phase::Reconnecting) {
                return Ok(());
            }
            let server = g
                .app_state
                .selected_server()
                .cloned()
                .ok_or("Не выбран сервер. Добавь ссылку или подписку.")?;
            g.generation += 1;
            g.phase = Phase::Connecting;
            g.error = None;
            g.ever_connected = false;
            g.attempts = 0;
            g.connected_at = None;
            g.connected_unix = None;
            g.logs.clear();
            (server, g.app_state.settings.clone(), g.generation)
        };
        self.emit(app);
        if let Err(e) = self.launch(app, &server, &settings, gen) {
            self.fail(app, gen, e.clone());
            return Err(e);
        }
        Ok(())
    }

    /// Переключает сервер без снятия kill switch.
    pub fn switch_server(self: &Arc<Self>, app: &AppHandle) -> Result<(), String> {
        let (server, settings, gen) = {
            let mut g = self.lock();
            let Some(server) = g.app_state.selected_server().cloned() else {
                return Ok(());
            };
            g.generation += 1;
            let old = g.engine.take();
            g.phase = Phase::Connecting;
            g.error = None;
            g.ever_connected = false;
            g.attempts = 0;
            g.connected_at = None;
            g.connected_unix = None;
            drop(g);
            if let Some(e) = old {
                e.stop();
                // Дать старому ядру отпустить TUN-адаптер, иначе новое не получит то же имя.
                std::thread::sleep(Duration::from_millis(700));
            }
            let g = self.lock();
            (server, g.app_state.settings.clone(), g.generation)
        };
        self.emit(app);
        if let Err(e) = self.launch(app, &server, &settings, gen) {
            self.fail(app, gen, e.clone());
            return Err(e);
        }
        Ok(())
    }

    fn launch(self: &Arc<Self>, app: &AppHandle, server: &Server, settings: &Settings, gen: u64) -> Result<(), String> {
        let core = self
            .core_path()
            .ok_or_else(|| format!("Не найдено ядро {}. Запусти scripts/fetch-core и пересобери приложение.", sys::core_binary_name()))?;

        let runtime_dir = self.data_dir.join("runtime");
        std::fs::create_dir_all(&runtime_dir).map_err(|e| format!("Не удалось создать папку: {e}"))?;
        let port = sys::free_local_port().ok_or("Не нашёл свободный порт")?;
        let secret = singbox::random_secret();
        let cfg = singbox::build_config(server, settings, &RuntimeOpts { clash_port: port, clash_secret: secret.clone() });
        let cfg_path = runtime_dir.join("config.json");
        std::fs::write(&cfg_path, serde_json::to_vec_pretty(&cfg).map_err(|e| e.to_string())?)
            .map_err(|e| format!("Не удалось записать конфиг: {e}"))?;

        // Осиротевшее ядро (после аварийного закрытия) держит TUN и ломает новое подключение.
        let _ = sys::run_powershell(&killswitch::kill_stale_core_script(&core.to_string_lossy()));

        if settings.kill_switch {
            self.engage(&core, settings)?;
            self.emit(app);
        }

        // Пока включалась блокировка (это секунды), пользователь мог нажать «Отключить»
        // или выбрать другой сервер. Тогда это подключение уже не актуально.
        if self.lock().generation != gen {
            return Ok(());
        }

        let this = Arc::clone(self);
        let app_cb = app.clone();
        let engine = Engine::start(&core, &cfg_path, &runtime_dir, move |ev| this.on_engine_event(&app_cb, gen, ev))
            .map_err(|e| e.to_string())?;

        {
            let mut g = self.lock();
            if g.generation != gen {
                drop(g);
                engine.stop();
                return Ok(());
            }
            g.clash = Some((port, secret));
            g.engine = Some(engine);
        }

        // Если ядро не поднялось вовремя, останавливаем его: дальше сработает on_exit.
        let this = Arc::clone(self);
        std::thread::spawn(move || {
            std::thread::sleep(CONNECT_TIMEOUT);
            let g = this.lock();
            if g.generation == gen && matches!(g.phase, Phase::Connecting | Phase::Reconnecting) {
                g.engine.as_ref().inspect(|e| e.stop());
            }
        });
        Ok(())
    }

    fn on_engine_event(self: &Arc<Self>, app: &AppHandle, gen: u64, ev: EngineEvent) {
        match ev {
            EngineEvent::Log(line) => {
                {
                    let mut g = self.lock();
                    if g.generation != gen {
                        return;
                    }
                    if g.logs.len() >= MAX_LOG_LINES {
                        g.logs.pop_front();
                    }
                    g.logs.push_back(line.clone());
                }
                let _ = app.emit("vpn://log", line);
            }
            EngineEvent::Started => {
                {
                    let mut g = self.lock();
                    if g.generation != gen {
                        return;
                    }
                    g.phase = Phase::Connected;
                    g.error = None;
                    g.ever_connected = true;
                    g.attempts = 0;
                    g.connected_at = Some(Instant::now());
                    g.connected_unix = Some(now_unix());
                }
                self.emit(app);
            }
            EngineEvent::Exited(code) => self.on_exit(app, gen, code),
        }
    }

    fn on_exit(self: &Arc<Self>, app: &AppHandle, gen: u64, code: Option<i32>) {
        enum Next {
            Fail(String),
            Retry(u64, u64),
            Giveup,
        }
        let next = {
            let mut g = self.lock();
            if g.generation != gen {
                return;
            }
            g.engine = None;
            g.clash = None;
            g.connected_at = None;
            g.connected_unix = None;
            if !g.ever_connected {
                let hint = g
                    .logs
                    .iter()
                    .rev()
                    .find(|l| l.contains("FATAL") || l.contains("ERROR"))
                    .cloned()
                    .unwrap_or_default();
                let code = code.map(|c| format!(" (код {c})")).unwrap_or_default();
                Next::Fail(format!("Не удалось подключиться{code}. {hint}").trim().to_string())
            } else if g.attempts < RECONNECT_DELAYS.len() {
                let delay = RECONNECT_DELAYS[g.attempts];
                g.attempts += 1;
                g.phase = Phase::Reconnecting;
                g.error = Some("Соединение потеряно, переподключаюсь…".into());
                g.generation += 1;
                Next::Retry(g.generation, delay)
            } else {
                let blocked = g.app_state.killswitch_engaged;
                g.phase = if blocked { Phase::Blocked } else { Phase::Disconnected };
                g.error = Some(if blocked {
                    "Соединение потеряно. Интернет заблокирован kill switch — нажми «Подключиться» или «Отключиться»."
                        .into()
                } else {
                    "Соединение потеряно.".into()
                });
                Next::Giveup
            }
        };
        match next {
            Next::Fail(msg) => self.fail(app, gen, msg),
            Next::Giveup => self.emit(app),
            Next::Retry(new_gen, delay) => {
                self.emit(app);
                let this = Arc::clone(self);
                let app = app.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(delay));
                    let ctx = {
                        let g = this.lock();
                        (g.generation == new_gen && g.phase == Phase::Reconnecting)
                            .then(|| g.app_state.selected_server().cloned().map(|s| (s, g.app_state.settings.clone())))
                            .flatten()
                    };
                    let Some((server, settings)) = ctx else { return };
                    if let Err(e) = this.launch(&app, &server, &settings, new_gen) {
                        this.on_exit_after_failed_launch(&app, new_gen, e);
                    }
                });
            }
        }
    }

    /// Запуск при переподключении не удался сразу (например, нет файла ядра).
    fn on_exit_after_failed_launch(self: &Arc<Self>, app: &AppHandle, gen: u64, msg: String) {
        {
            let mut g = self.lock();
            if g.generation != gen {
                return;
            }
            g.last_log_push(msg);
        }
        self.on_exit(app, gen, None);
    }

    /// Неудачное подключение: снимаем kill switch, чтобы не оставить пользователя без сети.
    fn fail(self: &Arc<Self>, app: &AppHandle, gen: u64, msg: String) {
        let engine = {
            let mut g = self.lock();
            if g.generation != gen {
                return;
            }
            g.phase = Phase::Disconnected;
            g.error = Some(msg);
            g.connected_at = None;
            g.connected_unix = None;
            g.clash = None;
            g.engine.take()
        };
        if let Some(e) = engine {
            e.stop();
        }
        if let Err(e) = self.disengage(false) {
            let mut g = self.lock();
            let prev = g.error.take().unwrap_or_default();
            g.error = Some(format!("{prev} Не удалось снять kill switch: {e}"));
        }
        self.emit(app);
    }

    pub fn disconnect(self: &Arc<Self>, app: &AppHandle) -> Result<(), String> {
        let engine = {
            let mut g = self.lock();
            g.generation += 1;
            g.phase = Phase::Disconnected;
            g.error = None;
            g.clash = None;
            g.connected_at = None;
            g.connected_unix = None;
            g.engine.take()
        };
        if let Some(e) = engine {
            e.stop();
        }
        let result = self.disengage(false);
        if let Err(e) = &result {
            self.lock().error = Some(format!("Не удалось снять kill switch: {e}"));
        }
        self.emit(app);
        result
    }

    /// Полная остановка при выходе из приложения.
    pub fn shutdown(self: &Arc<Self>) {
        let engine = {
            let mut g = self.lock();
            g.generation += 1;
            g.engine.take()
        };
        if let Some(e) = engine {
            e.stop();
        }
        let _ = self.disengage(false);
    }

    // ---------- kill switch ----------

    fn engage(&self, core: &Path, settings: &Settings) -> Result<(), String> {
        let _fw = self.fw_lock.lock().unwrap_or_else(|e| e.into_inner());
        self.engage_inner(core, settings)
    }

    fn engage_inner(&self, core: &Path, settings: &Settings) -> Result<(), String> {
        let need_backup = !self.lock().app_state.killswitch_engaged;
        if need_backup {
            let out = sys::run_powershell(&killswitch::query_policy_script())?;
            let backup = killswitch::parse_policy_output(&out);
            let mut g = self.lock();
            g.app_state.killswitch_backup = backup;
            // Флаг и бэкап должны лечь на диск ДО применения правил: если записать не удалось,
            // блокировку не включаем, иначе её нечем будет снять после сбоя.
            g.app_state.killswitch_engaged = true;
            if let Err(e) = self.persist_checked(&g) {
                g.app_state.killswitch_engaged = false;
                g.app_state.killswitch_backup.clear();
                return Err(e);
            }
        }
        let script = killswitch::engage_script(&KillSwitchParams {
            core_path: core.to_string_lossy().into_owned(),
            lan_bypass: settings.lan_bypass,
            ipv6: settings.ipv6,
        });
        if let Err(e) = sys::run_powershell(&script) {
            let _ = self.disengage_inner(true);
            return Err(format!("Не удалось включить kill switch: {e}"));
        }
        Ok(())
    }

    /// Снимает блокировку и возвращает политику брандмауэра. `force` — выполнить, даже если флага нет.
    pub fn disengage(&self, force: bool) -> Result<(), String> {
        let _fw = self.fw_lock.lock().unwrap_or_else(|e| e.into_inner());
        self.disengage_inner(force)
    }

    fn disengage_inner(&self, force: bool) -> Result<(), String> {
        let backup = {
            let g = self.lock();
            if !g.app_state.killswitch_engaged && !force {
                return Ok(());
            }
            g.app_state.killswitch_backup.clone()
        };
        // При ошибке флаг остаётся поднятым, и интерфейс предложит «Вернуть интернет».
        sys::run_powershell(&killswitch::restore_script(&backup))?;
        let mut g = self.lock();
        g.app_state.killswitch_engaged = false;
        g.app_state.killswitch_backup.clear();
        self.persist(&g);
        Ok(())
    }

    /// Проверка при запуске приложения: если от прошлого сеанса остались наши правила или флаг
    /// (сбой, потеря питания, повреждённый state.json), возвращаем сеть и гасим осиротевшее ядро.
    /// Источник истины — сами правила брандмауэра, а не только файл состояния.
    pub fn recover_if_stale(&self) -> Result<bool, String> {
        let flagged = self.lock().app_state.killswitch_engaged;
        let stale = match sys::run_powershell(&killswitch::query_state_script()) {
            Ok(out) => killswitch::parse_state_output(&out).is_stale() || flagged,
            Err(_) if flagged => true,
            Err(_) => false,
        };
        if let Some(core) = self.core_path() {
            let _ = sys::run_powershell(&killswitch::kill_stale_core_script(&core.to_string_lossy()));
        }
        if stale {
            self.disengage(true)?;
        }
        Ok(stale)
    }

    /// Применяет смену настройки kill switch во время активного соединения.
    pub fn apply_killswitch_setting(&self, app: &AppHandle) -> Result<(), String> {
        let (connected, settings) = {
            let g = self.lock();
            (g.phase == Phase::Connected, g.app_state.settings.clone())
        };
        if !connected {
            return Ok(());
        }
        let result = if settings.kill_switch {
            match self.core_path() {
                Some(core) => self.engage(&core, &settings),
                None => Err("ядро не найдено".into()),
            }
        } else {
            self.disengage(false)
        };
        self.emit(app);
        result
    }
}

impl Inner {
    fn last_log_push(&mut self, line: String) {
        if self.logs.len() >= MAX_LOG_LINES {
            self.logs.pop_front();
        }
        self.logs.push_back(format!("ERROR {line}"));
    }
}
