#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod airplay;
mod config;
mod system;
mod update;

use airplay::{Airplay, Launch, State, Status, Update};
use config::Config;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, RunEvent, WindowEvent};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

struct App {
    airplay: Airplay,
    config: Mutex<Config>,
    config_path: PathBuf,
    /// iPhone déjà autorisés.
    data_dir: PathBuf,
}

impl App {
    fn config(&self) -> Config {
        self.config.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn start(&self) -> Result<(), String> {
        let config = self.config();
        let result = match config.find_uxplay() {
            Some(program) => {
                let mut args = config.uxplay_args();
                args.extend(config.pin_args(&self.data_dir));
                let _ = std::fs::create_dir_all(&self.data_dir);
                self.airplay.start(Launch { program, args })
            }
            None => Err("Installation incomplète : réinstallez AirPlay Receiver.".into()),
        };
        if let Err(error) = &result {
            self.airplay.fail(error);
        }
        result
    }

    fn toggle(&self) {
        if self.airplay.is_running() {
            self.airplay.stop();
        } else {
            let _ = self.start(); // l'erreur est déjà affichée dans l'état
        }
    }
}

#[tauri::command]
fn get_config(app: tauri::State<App>) -> Config {
    app.config()
}

#[tauri::command(async)]
fn save_config(app: tauri::State<App>, config: Config) -> Result<(), String> {
    config.validate()?;
    let changed = config != app.config();
    config.save(&app.config_path)?;
    *app.config.lock().unwrap_or_else(|e| e.into_inner()) = config;
    if changed && app.airplay.is_running() {
        app.start()?;
    }
    Ok(())
}

#[tauri::command(async)]
fn start_server(app: tauri::State<App>) -> Result<(), String> {
    app.start()
}

#[tauri::command(async)]
fn stop_server(app: tauri::State<App>) {
    app.airplay.stop();
}

#[tauri::command]
fn get_status(app: tauri::State<App>) -> Status {
    app.airplay.status()
}

#[tauri::command]
fn get_logs(app: tauri::State<App>) -> Vec<String> {
    app.airplay.logs()
}

#[tauri::command(async)]
fn check_system(app: tauri::State<App>) -> system::Report {
    system::check(app.config().find_uxplay().as_deref())
}

#[tauri::command(async)]
fn add_firewall_rule(app: tauri::State<App>) -> Result<(), String> {
    let uxplay = app.config().find_uxplay().ok_or("uxplay.exe introuvable.")?;
    system::add_firewall_rule(&uxplay)
}

fn show_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// Exécute hors du fil de l'interface : arrêter UxPlay attend la fin du processus.
fn in_background(app: &AppHandle, action: impl FnOnce(&App) + Send + 'static) {
    let app = app.clone();
    std::thread::spawn(move || action(&app.state::<App>()));
}

fn state_label(state: State) -> &'static str {
    match state {
        State::Stopped => "Arrêté",
        State::Starting => "Démarrage…",
        State::Waiting => "En attente",
        State::Connected => "Connecté",
        State::Error => "Erreur",
    }
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let config_path = app.path().app_config_dir()?.join("config.json");
    let config = Config::load(&config_path);
    let data_dir = app.path().app_local_data_dir()?;

    let toggle = MenuItem::with_id(app, "toggle", "Démarrer / arrêter", true, None::<&str>)?;
    let show = MenuItem::with_id(app, "show", "Ouvrir", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quitter", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &toggle, &quit])?;
    let mut tray = TrayIconBuilder::with_id("tray")
        .tooltip("AirPlay Receiver : arrêté")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => show_window(app),
            "toggle" => in_background(app, App::toggle),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_window(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;

    let handle = app.handle().clone();
    let airplay = Airplay::new(move |update| match update {
        Update::Log(line) => {
            let _ = handle.emit("log", line);
        }
        Update::Status(status) => {
            if let Some(tray) = handle.tray_by_id("tray") {
                let label = state_label(status.state);
                let _ = tray.set_tooltip(Some(format!("AirPlay Receiver : {label}")));
            }
            // Sans la fenêtre, le code resterait invisible.
            if status.pin.is_some() {
                show_window(&handle);
            }
            let _ = handle.emit("status", status);
        }
    });

    let autostart = config.autostart;
    app.manage(App { airplay, config: Mutex::new(config), config_path, data_dir });

    // Ctrl+Alt+A : démarrer/arrêter. Ctrl+Alt+R : relancer. Ctrl+Alt+O : ouvrir.
    let keys = [Code::KeyA, Code::KeyR, Code::KeyO];
    for code in keys {
        let shortcut = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), code);
        let registered = app.global_shortcut().on_shortcut(shortcut, move |app, _, event| {
            if event.state != ShortcutState::Pressed {
                return;
            }
            match code {
                Code::KeyA => in_background(app, App::toggle),
                Code::KeyR => in_background(app, |a| {
                    let _ = a.start();
                }),
                _ => show_window(app),
            }
        });
        // Un raccourci déjà pris par un autre logiciel ne doit pas empêcher le démarrage.
        if let Err(error) = registered {
            eprintln!("raccourci {code:?} indisponible : {error}");
        }
    }

    if autostart {
        in_background(app.handle(), |a| {
            let _ = a.start();
        });
    }
    Ok(())
}

fn main() {
    tauri::Builder::default()
        // Doit rester le premier plugin : une seconde instance se battrait pour les ports.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show_window(app)))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(update::Pending::default())
        .setup(setup)
        .on_window_event(|window, event| {
            // Fermer la fenêtre réduit dans la zone de notification.
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_config,
            save_config,
            start_server,
            stop_server,
            get_status,
            get_logs,
            check_system,
            add_firewall_rule,
            update::check_update,
            update::install_update
        ])
        .build(tauri::generate_context!())
        .expect("échec du démarrage de Tauri")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                app.state::<App>().airplay.stop();
            }
        });
}
