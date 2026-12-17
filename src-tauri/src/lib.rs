mod commands;
mod sys;
mod vpn;

use std::sync::Arc;

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, RunEvent, WindowEvent};

use vpn::{Phase, Vpn};

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn toggle_connection(app: &AppHandle) {
    let vpn = app.state::<Arc<Vpn>>().inner().clone();
    let app = app.clone();
    std::thread::spawn(move || {
        let result = match vpn.snapshot().phase {
            Phase::Disconnected | Phase::Blocked => vpn.connect(&app),
            _ => vpn.disconnect(&app),
        };
        if let Err(e) = result {
            eprintln!("{e}");
        }
    });
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "Открыть Aegis", true, None::<&str>)?;
    let toggle = MenuItem::with_id(app, "toggle", "Подключить / отключить", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Выход", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &toggle, &quit])?;

    let mut builder = TrayIconBuilder::with_id("main")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .tooltip("Aegis VPN")
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => show_main(app),
            "toggle" => toggle_connection(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app)))
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let resource_dir = app.path().resource_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let vpn = Vpn::new(data_dir, resource_dir);
            app.manage(vpn.clone());
            build_tray(app.handle())?;

            let handle = app.handle().clone();
            std::thread::spawn(move || {
                // Если прошлый запуск завершился аварийно и оставил блокировку, снимаем её:
                // без запущенного туннеля блокировка только отрезает пользователя от сети.
                if let Err(e) = vpn.recover_if_stale() {
                    eprintln!("не удалось снять kill switch после сбоя: {e}");
                }
                vpn.emit(&handle);
                if vpn.read(|s| s.settings.auto_connect) {
                    if let Err(e) = vpn.connect(&handle) {
                        eprintln!("автоподключение: {e}");
                    }
                }
            });

            if vpn_start_minimized(app.handle()) {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.hide();
                }
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // Крестик сворачивает в трей, выход — через меню трея.
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_snapshot,
            commands::get_logs,
            commands::connect,
            commands::disconnect,
            commands::recover_internet,
            commands::select_server,
            commands::remove_server,
            commands::remove_subscription,
            commands::update_settings,
            commands::import_text,
            commands::refresh_subscription,
            commands::get_traffic,
            commands::get_latency,
            commands::ping_servers,
            commands::list_processes,
            commands::get_app_icons,
            commands::pick_exe,
        ])
        .build(tauri::generate_context!())
        .expect("ошибка при создании приложения");

    app.run(|app, event| {
        if let RunEvent::Exit = event {
            if let Some(vpn) = app.try_state::<Arc<Vpn>>() {
                vpn.shutdown();
            }
        }
    });
}

fn vpn_start_minimized(app: &AppHandle) -> bool {
    app.try_state::<Arc<Vpn>>()
        .map(|v| v.read(|s| s.settings.start_minimized))
        .unwrap_or(false)
}
