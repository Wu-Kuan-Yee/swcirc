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
    let builder = tauri::Builder::default();

    // The desktop shell gets a native save dialog for exporting the current
    // design. Browser builds use the File System Access API or a download
    // fallback instead; the mobile shell keeps its smaller plugin set.
    #[cfg(desktop)]
    let builder = builder
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![save_text_file]);

    builder
        .run(tauri::generate_context!())
        .expect("failed to start the swcirc application");
}

/// Ask the operating system for a save location and write the design text there.
///
/// Returns `Ok(None)` when the user cancels the native dialog.
#[cfg(desktop)]
#[tauri::command]
async fn save_text_file(
    app: tauri::AppHandle,
    default_name: String,
    contents: String,
) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;

    let selected = app
        .dialog()
        .file()
        .set_file_name(&default_name)
        .add_filter("swcirc design", &["swcirc", "txt"])
        .blocking_save_file();

    let Some(selected) = selected else {
        return Ok(None);
    };
    let path = selected.into_path().map_err(|error| error.to_string())?;
    std::fs::write(&path, contents)
        .map_err(|error| format!("could not write {}: {error}", path.display()))?;
    Ok(Some(path.display().to_string()))
}
