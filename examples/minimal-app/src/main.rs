//! The smallest Tauri v2 app that updates itself from its GitHub Releases.
//!
//! Set `DEMO_DEV_RELEASE_DIR` to a folder with a `release.json` and the assets to try an update
//! without GitHub. The plugin honours it only in debug builds, or in a release build with its
//! feature `dev-release-dir`; otherwise it logs a warning and uses GitHub.

use std::env;
use std::path::PathBuf;

use tauri_plugin_self_update::{AppIdentity, Builder, GitHubRepo, helper};

/// The one description of the app, shared by the helper and the plugin.
fn app() -> AppIdentity {
    AppIdentity::new("Minimal App", "minimal-app").bundle_identifier("org.example.minimal-app")
}

fn main() {
    // First thing: the process may be the swap helper, which has no window.
    if let Some(exit_code) = helper::run_if_requested(&app()) {
        std::process::exit(exit_code);
    }
    let updates = Builder::new(app(), GitHubRepo::new("example", "minimal-app"))
        .dev_release_dir(env::var_os("DEMO_DEV_RELEASE_DIR").map(PathBuf::from))
        .build();
    tauri::Builder::default()
        .plugin(updates)
        .run(tauri::generate_context!())
        .expect("run the app");
}
