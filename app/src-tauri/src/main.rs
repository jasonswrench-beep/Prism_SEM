//! The Prism SEM desktop app: a window around the React interface, with one door to the engine.
//!
//! The interface calls `invoke('call', { cmd, args })`; this hands it to the same command layer the tests and the
//! development server use (crates/prism-sem-app), so what ships is what was tested. Nothing here decides anything.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};

use prism_sem_app::{run, Session};
use serde_json::Value;
use tauri::{Manager, RunEvent, State, Url};
use tauri_plugin_window_state::StateFlags;

struct Engine(Arc<Mutex<Session>>);

/// Runs one command on a thread of its own, so a long estimation never freezes the window, its progress or its Stop.
#[tauri::command]
async fn call(cmd: String, args: Option<Value>, engine: State<'_, Engine>) -> Result<Value, String> {
    let session = engine.0.clone();
    tauri::async_runtime::spawn_blocking(move || run(&session, &cmd, args.unwrap_or(Value::Null))).await.map_err(|e| e.to_string())?
}

/// A file Prism SEM was asked to open that the window hasn't taken yet: a project double-clicked in File Explorer or
/// Finder, or a data file sent by another program such as Prism Statistics.
struct Asked(Mutex<Option<PathBuf>>);

impl Asked {
    fn file(&self) -> MutexGuard<'_, Option<PathBuf>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Gives out that file, once.
#[tauri::command]
fn opened_with(asked: State<'_, Asked>) -> Option<String> {
    asked.file().take().map(|p| p.to_string_lossy().into_owned())
}

const OPENS: [&str; 11] = ["psem", "csv", "tsv", "txt", "xlsx", "xlsm", "sav", "zsav", "dta", "sas7bdat", "jasp"];

fn given<P: Into<PathBuf>>(files: impl Iterator<Item = P>) -> Option<PathBuf> {
    files.map(Into::into).find(|p| p.extension().is_some_and(|e| OPENS.iter().any(|o| e.eq_ignore_ascii_case(o))) && p.is_file())
}

/// Whether an address is the program's own page: `tauri://localhost`, which Windows writes `http://tauri.localhost`.
fn own_page(url: &Url) -> bool {
    match url.scheme() {
        "tauri" => url.host_str() == Some("localhost"),
        "http" | "https" => url.host_str() == Some("tauri.localhost") && url.port().is_none(),
        _ => false,
    }
}

/// Tauri's usual Mac menu, except that Quit closes the window, so it asks about unsaved work as the close button does.
#[cfg(target_os = "macos")]
fn mac_menu(handle: &tauri::AppHandle) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
    use tauri::menu::{Menu, MenuItem};
    let menu = Menu::default(handle)?;
    if let Some(own) = menu.items()?.first().and_then(|m| m.as_submenu()) {
        own.remove_at(own.items()?.len() - 1)?;
        own.append(&MenuItem::with_id(handle, "quit", "Quit Prism SEM", true, Some("Cmd+Q"))?)?;
    }
    Ok(menu)
}

fn main() {
    let builder = tauri::Builder::default();
    #[cfg(target_os = "macos")]
    let builder = builder.menu(mac_menu).on_menu_event(|handle, event| {
        if event.id() == "quit" {
            match handle.get_webview_window("main") {
                Some(window) => drop(window.close()),
                None => handle.exit(0),
            }
        }
    });
    let app = builder
        .manage(Asked(Mutex::new(given(std::env::args_os().skip(1)))))
        .plugin(tauri_plugin_dialog::init())
        // The window opens where it was closed, or on the main display when that one is gone.
        .plugin(tauri_plugin_window_state::Builder::new().with_state_flags(StateFlags::POSITION | StateFlags::SIZE | StateFlags::MAXIMIZED).build())
        // The window shows the program and nothing else, whatever is dropped on it or linked to.
        .plugin(tauri::plugin::Builder::<tauri::Wry>::new("own-page").on_navigation(|_, url| own_page(url)).build())
        .setup(|app| {
            // Unsaved work is copied to the app's own data folder every half minute, for recovery after a crash.
            let session = match app.path().app_local_data_dir() {
                Ok(dir) => Session::with_recovery(dir.join("recovery")),
                Err(_) => Session::default(),
            };
            app.manage(Engine(Arc::new(Mutex::new(session))));
            let handle = app.handle().clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(std::time::Duration::from_secs(30));
                autosave(&handle);
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![call, opened_with])
        .build(tauri::generate_context!())
        .expect("the Prism SEM window could not start");
    app.run(|handle, event| match event {
        // On the way out, bring the recovery copy up to date: removed when everything was saved, kept when it wasn't.
        RunEvent::Exit => autosave(handle),
        // A Mac hands files over in an event, at the start or while the program is running, and not as arguments.
        #[cfg(target_os = "macos")]
        RunEvent::Opened { urls } => {
            if let Some(file) = given(urls.iter().filter_map(|u| u.to_file_path().ok())) {
                *handle.state::<Asked>().file() = Some(file);
                // The window asks for the file when it starts; one that is already there is told to ask again.
                let _ = tauri::Emitter::emit(handle, "file-asked", ());
            }
        }
        _ => {}
    });
}

fn autosave(handle: &tauri::AppHandle) {
    if let Some(engine) = handle.try_state::<Engine>() {
        let _ = run(&engine.0, "autosave", Value::Null);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_stays_on_its_own_page() {
        let own = |u: &str| own_page(&Url::parse(u).unwrap());
        assert!(own("tauri://localhost/") && own("http://tauri.localhost/index.html#x"));
        for u in ["https://example.com/", "http://tauri.localhost.example.com/", "http://tauri.localhost:8080/", "http://localhost/", "file:///C:/page.html", "data:text/html,x"] {
            assert!(!own(u), "{u}");
        }
    }

    #[test]
    fn a_data_file_or_a_project_is_opened_and_anything_else_is_not() {
        let dir = std::env::temp_dir().join(format!("prism-sem-args-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = |n: &str| {
            let p = dir.join(n);
            std::fs::write(&p, "x").unwrap();
            p.into_os_string()
        };
        let (sav, exe) = (file("from statistics.SAV"), file("tool.exe"));
        assert_eq!(given([exe.clone(), "--flag".into(), sav.clone()].into_iter()), Some(sav.into()));
        assert_eq!(given([exe, dir.join("gone.psem").into_os_string()].into_iter()), None);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
