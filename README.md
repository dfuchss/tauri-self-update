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

- `tauri-self-update`: the updater.
- `tauri-self-update-protocol`: the serde types and names shared with the UI (`UpdateCommand`,
  `UpdateStatus`); compiles to wasm32.

## Use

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

Each release has to publish the assets and a `SHA256SUMS` file (`sha256sum` output over
them). The macOS bundle must carry the configured bundle identifier and the release version
as `CFBundleShortVersionString`.

## Development

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## License

MIT, see [LICENSE](LICENSE).
