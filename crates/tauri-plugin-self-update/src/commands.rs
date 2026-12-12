//! The commands the UI invokes (`plugin:self-update|…`).

#![expect(
    clippy::needless_pass_by_value,
    reason = "Tauri commands receive their arguments by value"
)]

use tauri::{AppHandle, Runtime};
use tauri_self_update::{UpdateCommand, UpdateStatus, UpdaterAction};

use crate::state::state_of;

/// The updater's status; `None` when the updater could not start.
#[tauri::command]
pub(crate) fn get_status<R: Runtime>(app: AppHandle<R>) -> Option<UpdateStatus> {
    state_of(&app).map(|state| state.updater.status())
}

/// Carries out an [`UpdateCommand`] of the UI.
#[tauri::command]
pub(crate) fn command<R: Runtime>(app: AppHandle<R>, command: UpdateCommand) {
    let Some(state) = state_of(&app) else {
        return;
    };
    match state.updater.handle(&command) {
        UpdaterAction::None => {}
        UpdaterAction::Quit => (state.quit)(&app),
        UpdaterAction::OpenUrl(url) => {
            // Without a browser there is nothing more to do; the UI keeps showing the status.
            let _ = tauri_plugin_opener::open_url(url, None::<&str>);
        }
    }
}
