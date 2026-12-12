//! Leptos (csr) bindings for the `tauri-plugin-self-update` plugin, for apps that set
//! `withGlobalTauri` (they reach the backend through `window.__TAURI__`).
//!
//! Call [`provide_update_status`] once near the root of the UI, then either place the
//! ready-made [`UpdatesSection`] (texts from [`Labels`]) or build your own UI from
//! [`use_update_status`] and [`send`]. A demo page shown in a real window calls
//! [`provide_offline_update_status`] instead, so it never reaches the backend.

mod bridge;
mod labels;
pub mod section;
mod status;

pub use labels::Labels;
pub use section::UpdatesSection;
pub use status::{provide_offline_update_status, provide_update_status, send, use_update_status};
pub use tauri_self_update_protocol::{UpdateCommand, UpdateState, UpdateStatus};
