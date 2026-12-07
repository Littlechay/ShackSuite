// Hides the console window in release builds on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod server;

use tauri::RunEvent;

fn main() {
    // The Shack Suite package carries the Shack Server beside this program. When it is there
    // and no server is already running, start it, and stop it again when the Logbook closes.
    // The Logbook-only package has no server beside it, and connects to one run separately.
    let started = server::start_bundled();

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .build(tauri::generate_context!())
        .expect("error while building the Shack Suite Logbook")
        .run(move |_app, event| {
            if let RunEvent::Exit = event {
                server::stop(&started);
            }
        });
}
