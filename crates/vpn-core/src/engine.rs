//! Управление процессом sing-box: запуск, чтение логов, остановка.

use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use crate::error::{Error, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineEvent {
    Log(String),
    /// Ядро сообщило, что запущено и туннель поднят.
    Started,
    /// Процесс завершился (код, если есть). Приходит всегда ровно один раз.
    Exited(Option<i32>),
}

pub struct Engine {
    child: Arc<Mutex<Child>>,
}

impl Engine {
    /// Запускает `binary run -c config -D workdir`.
    pub fn start(
        binary: &Path,
        config: &Path,
        workdir: &Path,
        on_event: impl Fn(EngineEvent) + Send + Sync + 'static,
    ) -> Result<Engine> {
        let mut cmd = Command::new(binary);
        cmd.arg("run").arg("-c").arg(config).arg("-D").arg(workdir);
        Self::spawn(cmd, on_event)
    }

    fn spawn(mut cmd: Command, on_event: impl Fn(EngineEvent) + Send + Sync + 'static) -> Result<Engine> {
        cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        let mut child = cmd
            .spawn()
            .map_err(|e| Error::Other(format!("не удалось запустить ядро: {e}")))?;
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        let child = Arc::new(Mutex::new(child));
        let on_event = Arc::new(on_event);

        let (done_tx, done_rx) = std::sync::mpsc::channel::<()>();
        let mut readers = 0usize;
        for stream in [stdout.map(Box::new).map(|s| s as Box<dyn std::io::Read + Send>), stderr.map(Box::new).map(|s| s as Box<dyn std::io::Read + Send>)]
            .into_iter()
            .flatten()
        {
            let cb = Arc::clone(&on_event);
            let done = done_tx.clone();
            readers += 1;
            thread::spawn(move || {
                for line in BufReader::new(stream).lines().map_while(|l| l.ok()) {
                    if line.contains("sing-box started") {
                        cb(EngineEvent::Started);
                    }
                    cb(EngineEvent::Log(line));
                }
                let _ = done.send(());
            });
        }

        // Наблюдатель: ждёт завершения, дочитывает логи и шлёт Exited ровно один раз.
        let watcher_child = Arc::clone(&child);
        thread::spawn(move || {
            let code = loop {
                let status = watcher_child.lock().map(|mut c| c.try_wait());
                match status {
                    Ok(Ok(Some(st))) => break st.code(),
                    Ok(Ok(None)) => {}
                    _ => break None,
                }
                thread::sleep(Duration::from_millis(150));
            };
            // Дочитываем хвост логов, но не зависаем, если у процесса остались
            // дочерние процессы, удерживающие трубы открытыми.
            for _ in 0..readers {
                if done_rx.recv_timeout(Duration::from_secs(1)).is_err() {
                    break;
                }
            }
            on_event(EngineEvent::Exited(code));
        });

        Ok(Engine { child })
    }

    /// Останавливает процесс. Повторный вызов безопасен.
    pub fn stop(&self) {
        if let Ok(mut c) = self.child.lock() {
            let _ = c.kill();
        }
    }

    pub fn is_running(&self) -> bool {
        self.child
            .lock()
            .map(|mut c| matches!(c.try_wait(), Ok(None)))
            .unwrap_or(false)
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::sync::mpsc;

    fn collect(cmd: Command, stop_after_ms: Option<u64>) -> Vec<EngineEvent> {
        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        let engine = Engine::spawn(cmd, move |e| {
            let _ = tx.lock().unwrap().send(e);
        })
        .unwrap();
        if let Some(ms) = stop_after_ms {
            thread::sleep(Duration::from_millis(ms));
            assert!(engine.is_running());
            engine.stop();
        }
        let mut events = Vec::new();
        loop {
            let e = rx.recv_timeout(Duration::from_secs(5)).expect("событие Exited не пришло");
            let done = matches!(e, EngineEvent::Exited(_));
            events.push(e);
            if done {
                return events;
            }
        }
    }

    #[test]
    fn started_and_exit_code() {
        let mut cmd = Command::new("sh");
        cmd.args(["-c", "echo hello; echo 'INFO sing-box started (0.1s)' >&2; exit 3"]);
        let ev = collect(cmd, None);
        assert!(ev.contains(&EngineEvent::Started));
        assert!(ev.contains(&EngineEvent::Log("hello".into())));
        assert_eq!(ev.last(), Some(&EngineEvent::Exited(Some(3))));
        assert_eq!(ev.iter().filter(|e| matches!(e, EngineEvent::Exited(_))).count(), 1);
    }

    #[test]
    fn stop_kills_process() {
        let mut cmd = Command::new("sh");
        cmd.args(["-c", "sleep 30"]);
        let ev = collect(cmd, Some(200));
        assert!(matches!(ev.last(), Some(EngineEvent::Exited(_))));
    }

    #[test]
    fn missing_binary_is_error() {
        let cmd = Command::new("/definitely/not/here");
        assert!(Engine::spawn(cmd, |_| {}).is_err());
    }
}
