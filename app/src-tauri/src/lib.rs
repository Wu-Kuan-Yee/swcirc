//! Entry point shared by the desktop and mobile application shells.
//!
//! The user interface is the static web application built into `web/dist`
//! (`scripts/build-web.sh`). It talks to the synthesis engine through the
//! WebAssembly module documented in `docs/wasm-abi.md`, so the Rust side only
//! needs to create the native window and host the assets: no custom commands,
//! plugins, shell access or network permissions are registered.
//!
//! Tauri 2 requires this signature for the iOS and Android entry point, hence
//! the `mobile_entry_point` attribute.

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("failed to start the swcirc application");
}
