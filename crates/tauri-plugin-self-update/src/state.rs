//! What the plugin keeps as Tauri state while the updater runs.

use std::sync::Arc;

use tauri::{AppHandle, Manager, Runtime};
use tauri_self_update::Updater;

/// Quits the app; called when the user applies a staged update.
pub(crate) type QuitHook<R> = Arc<dyn Fn(&AppHandle<R>) + Send + Sync>;

/// The running updater and how to quit the app. Absent when the updater could not start.
pub(crate) struct PluginState<R: Runtime> {
    pub(crate) updater: Updater,
    pub(crate) quit: QuitHook<R>,
}

/// The plugin state of `app`, if the updater started.
pub(crate) fn state_of<R: Runtime>(app: &AppHandle<R>) -> Option<tauri::State<'_, PluginState<R>>> {
    app.try_state::<PluginState<R>>()
}
