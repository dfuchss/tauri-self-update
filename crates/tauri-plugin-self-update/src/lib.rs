//! A Tauri v2 plugin that updates an app from its GitHub Releases (see [`tauri_self_update`]).
//!
//! The plugin starts the updater when the app starts, tells the UI about every status change
//! (event [`EVENT_STATUS`]), answers the UI's commands (`get_status` and `command`, allowed by
//! the permission `self-update:default`) and hands over to the swap helper when the app exits.
//!
//! ```ignore
//! use tauri_plugin_self_update::{AppIdentity, Builder, GitHubRepo, helper};
//!
//! fn app() -> AppIdentity {
//!     AppIdentity::new("Demo", "demo").bundle_identifier("org.example.demo")
//! }
//!
//! fn main() {
//!     // First thing: the process may be the swap helper.
//!     if let Some(exit_code) = helper::run_if_requested(&app()) {
//!         std::process::exit(exit_code);
//!     }
//!     tauri::Builder::default()
//!         .plugin(Builder::new(app(), GitHubRepo::new("example", "demo")).build())
//!         .run(tauri::generate_context!())
//!         .expect("run the app");
//! }
//! ```

mod builder;
mod commands;
mod start;
mod state;

pub use builder::Builder;
pub use tauri_self_update::{
    AppIdentity, AssetNaming, GitHubRepo, LogSink, UpdateCommand, UpdateState, UpdateStatus, helper,
};
pub use tauri_self_update_protocol::EVENT_STATUS;
