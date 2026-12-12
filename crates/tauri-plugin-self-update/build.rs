//! Generates the permissions of the plugin's commands.

/// The commands of the plugin, as in `src/commands.rs`.
const COMMANDS: &[&str] = &["get_status", "command"];

fn main() {
    tauri_plugin::Builder::new(COMMANDS).build();
}
