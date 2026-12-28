//! Configures and builds the plugin.

use std::path::PathBuf;
use std::sync::Arc;

use tauri::plugin::TauriPlugin;
use tauri::{AppHandle, RunEvent, Runtime, generate_handler};
use tauri_self_update::{AppIdentity, AssetNaming, GitHubRepo, LogSink};

use crate::state::{QuitHook, state_of};
use crate::{commands, start};

/// Configures the updater plugin; [`Builder::build`] makes the plugin.
pub struct Builder<R: Runtime> {
    pub(crate) app: AppIdentity,
    pub(crate) repo: GitHubRepo,
    pub(crate) assets: AssetNaming,
    pub(crate) data_dir: Option<PathBuf>,
    pub(crate) dev_release_dir: Option<PathBuf>,
    pub(crate) log: LogSink,
    pub(crate) quit: QuitHook<R>,
    pub(crate) emit_to: Option<String>,
    pub(crate) manual_checks_only: bool,
}

impl<R: Runtime> Builder<R> {
    /// Updates `app` from the releases of `repo`, with the default asset names, the state in the
    /// app's data directory, no log, `app.exit(0)` to quit and the status sent to all windows.
    #[must_use]
    pub fn new(app: AppIdentity, repo: GitHubRepo) -> Self {
        Builder {
            app,
            repo,
            assets: AssetNaming::default(),
            data_dir: None,
            dev_release_dir: None,
            log: Arc::new(|_line| {}),
            quit: Arc::new(|app| app.exit(0)),
            emit_to: None,
            manual_checks_only: false,
        }
    }

    /// How the release assets are named.
    #[must_use]
    pub fn assets(mut self, assets: AssetNaming) -> Self {
        self.assets = assets;
        self
    }

    /// Where the updater keeps its state and downloads; default: the app's data directory.
    #[must_use]
    pub fn data_dir(mut self, data_dir: PathBuf) -> Self {
        self.data_dir = Some(data_dir);
        self
    }

    /// Serves releases from a local folder instead of GitHub (a `release.json` and the assets,
    /// see [`tauri_self_update::DirectorySource`]) and lets a debug build update itself, to try
    /// the whole update by hand. `None` (the default) uses GitHub.
    ///
    /// Only a debug build honours it, or a release build with the crate feature
    /// `dev-release-dir` (to test a release bundle); any other build writes a warning to the
    /// [`log`](Self::log) sink and uses GitHub. Releases are not signed and the folder brings its own checksums, so a shipped
    /// build must not install from a folder that anyone who sets its environment can choose.
    #[must_use]
    pub fn dev_release_dir(mut self, dir: Option<PathBuf>) -> Self {
        self.dev_release_dir = dir;
        self
    }

    /// Receives the updater's log lines; default: discarded.
    #[must_use]
    pub fn log(mut self, log: LogSink) -> Self {
        self.log = log;
        self
    }

    /// Quits the app when the user applies an update; it has to end the app, which then starts
    /// the swap helper. Default: `app.exit(0)`. Use it to run the app's own shutdown first.
    #[must_use]
    pub fn on_quit(mut self, quit: impl Fn(&AppHandle<R>) + Send + Sync + 'static) -> Self {
        self.quit = Arc::new(quit);
        self
    }

    /// Sends the status only to the window with this label; default: to all windows.
    #[must_use]
    pub fn emit_to(mut self, label: impl Into<String>) -> Self {
        self.emit_to = Some(label.into());
        self
    }

    /// No automatic checks at all: no check at startup or later, whatever an earlier run
    /// stored, and `set_auto_check` has no effect. Nothing reaches the network until the user
    /// checks by hand (`check_now`); the UI offers no switch for automatic checks. Default:
    /// automatic checks, which the user can turn off.
    #[must_use]
    pub fn manual_checks_only(mut self) -> Self {
        self.manual_checks_only = true;
        self
    }

    /// The plugin, to register with `tauri::Builder::plugin`.
    #[must_use]
    pub fn build(self) -> TauriPlugin<R> {
        tauri::plugin::Builder::new(tauri_self_update_protocol::PLUGIN_NAME)
            .invoke_handler(generate_handler![commands::get_status, commands::command])
            .setup(move |app, _api| {
                let log = Arc::clone(&self.log);
                if let Err(error) = start::start(self, app) {
                    log(&format!("updater: could not start: {error}"));
                }
                Ok(())
            })
            .on_event(|app, event| {
                if let RunEvent::Exit = event {
                    launch_pending_helper(app);
                }
            })
            .build()
    }
}

/// Starts the swap helper if the user chose to update; the app has just exited.
fn launch_pending_helper<R: Runtime>(app: &AppHandle<R>) {
    if let Some(state) = state_of(app) {
        // The updater logs whether a helper started.
        let _ = state.updater.launch_pending_helper();
    }
}
