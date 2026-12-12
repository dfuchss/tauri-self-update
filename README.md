# tauri-self-update

Self-update for Rust and Tauri apps from GitHub Releases on macOS, Linux and Windows.

The updater checks the latest release of your GitHub repository, downloads the asset for the
running machine, verifies it against the release's `SHA256SUMS` and stages it next to the
installation. When the user applies the update, the app quits and a helper (the installed app
itself, started with `--<slug>-apply-update`) swaps the installation: on Linux in one atomic
rename, on macOS and Windows with a rollback on failure. macOS opens the app again.

| platform | release asset (default naming) | updates itself when |
|---|---|---|
| macOS | `<slug>-macos-<arm64\|x86_64>.zip` (zip of the `.app`) | the bundle lies in `/Applications` or `~/Applications` |
| Linux | `<slug>-linux-<arch>.AppImage` or `<slug>-linux-<arch>` | it runs as the `AppImage` or the plain program, in a folder the user may write to |
| Windows | `<slug>-windows-<arch>.exe` | it runs as the downloaded executable, in a folder the user may write to |

Releases are unsigned; the checksum file guards against broken or swapped downloads, not
against a compromised release.

## Crates

- `tauri-self-update`: the updater (no Tauri dependency, usable by any Rust app).
- `tauri-self-update-protocol`: the serde types and names shared with the UI (`UpdateCommand`,
  `UpdateStatus`); compiles to wasm32.
- `tauri-plugin-self-update`: the Tauri v2 plugin around the updater; the only backend
  dependency a Tauri app needs.
- `tauri-self-update-leptos`: Leptos (csr, wasm) bindings: the status as a context and a
  ready-made, styleable updates section.
- `examples/minimal-app`: the smallest Tauri app using the plugin, with a plain HTML UI.

## Use in a Tauri app

```rust
use tauri_plugin_self_update::{AppIdentity, Builder, GitHubRepo, helper};

fn app() -> AppIdentity {
    AppIdentity::new("Demo", "demo").bundle_identifier("org.example.demo")
}

fn main() {
    // First thing: the process may be the swap helper.
    if let Some(exit_code) = helper::run_if_requested(&app()) {
        std::process::exit(exit_code);
    }
    tauri::Builder::default()
        .plugin(Builder::new(app(), GitHubRepo::new("example", "demo")).build())
        .run(tauri::generate_context!())
        .expect("run the app");
}
```

Grant the window the permission `self-update:default`, and show the status with
`<UpdatesSection/>` of the Leptos crate or with `window.__TAURI__` (commands
`plugin:self-update|get_status` and `plugin:self-update|command`, event
`self-update://status`). Step by step: [docs/INTEGRATION.md](docs/INTEGRATION.md).

## Use without Tauri

```rust
use std::sync::Arc;

use tauri_self_update::{
    AppIdentity, AssetNaming, GitHubRepo, GitHubSource, Updater, UpdaterConfig, Version,
};

fn app() -> AppIdentity {
    AppIdentity::new("Demo", "demo").bundle_identifier("org.example.demo")
}

fn main() {
    // First thing: the process may be the swap helper.
    if let Some(exit_code) = tauri_self_update::helper::run_if_requested(&app()) {
        std::process::exit(exit_code);
    }

    let version = env!("CARGO_PKG_VERSION");
    let config = UpdaterConfig {
        app: app(),
        repo: GitHubRepo::new("example", "demo"),
        assets: AssetNaming::default(),
        current_version: Version::parse(version),
        location: tauri_self_update::install_location(&app(), cfg!(debug_assertions)),
        data_dir: "/path/to/app/data".into(),
    };
    let source = Box::new(GitHubSource::new(&app(), version));
    let updater = Updater::new(config, source, Arc::new(|_line| {}), Arc::new(|_status| {}));
    updater.start().expect("updater thread");
    // Forward the UI's UpdateCommands to `updater.handle(..)` and carry out the returned
    // UpdaterAction; call `updater.launch_pending_helper()` when the app exits.
}
```

What a release has to contain (assets, `SHA256SUMS`, macOS bundle, tags), with a GitHub
Actions example: [docs/RELEASING.md](docs/RELEASING.md).

## Development

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p tauri-self-update-leptos --target wasm32-unknown-unknown -- -D warnings
cargo test
```

The Leptos crate is wasm-only and not a default member of the workspace; building the example
app on Linux needs the WebKitGTK packages (see the CI workflow).

## License

MIT, see [LICENSE](LICENSE).
