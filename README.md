# tauri-self-update

Self-update for Rust and Tauri v2 apps from GitHub Releases on macOS, Linux and Windows.

## How it works

The updater checks the latest release of your GitHub repository (drafts and pre-releases are
ignored) shortly after startup and every few hours, or when the user asks (an app can also
[check by hand only](#manual-checks-only)). If the release is newer, it
downloads the asset for the running machine, verifies it against the release's `SHA256SUMS`
and stages it next to the installation (`<install>.new-update`); the running installation is
never written. The UI shows the status ("available", "downloading", "ready"). When the user
applies the update, the app quits and a helper, the installed app itself started with
`--<slug>-apply-update`, waits for the exit and swaps the installations: on Linux in one atomic
rename, on macOS and Windows with a rollback on failure. On macOS the helper opens the app
again; on Linux and Windows the user starts it.

## Platforms and packaging

| platform | release asset (default naming) | updates itself when |
|---|---|---|
| macOS | `<slug>-macos-<arm64\|x86_64>.zip` (zip of the `.app`) | the bundle lies in `/Applications` or `~/Applications` |
| Linux | `<slug>-linux-<arch>.AppImage` or `<slug>-linux-<arch>` | it runs as the `AppImage` or the plain program, in a folder the user may write to |
| Windows | `<slug>-windows-<arch>.exe` | it runs as the downloaded executable, in a folder the user may write to |

`<arch>` is `x86_64` or `aarch64`. Where an app cannot update itself (for example a macOS
bundle outside the Applications folders), the status says why and the UI offers the release
page instead.

## Crates

| crate | use it for |
|---|---|
| `tauri-plugin-self-update` | **A Tauri v2 app's backend.** The only backend dependency needed; it re-exports `AppIdentity`, `GitHubRepo`, `AssetNaming` and `helper`. |
| `tauri-self-update-leptos` | A Leptos 0.8 (csr, wasm) UI: the status as a context and a ready-made updates section. |
| `tauri-self-update-protocol` | Another Rust/wasm UI: the serde types and names (`UpdateCommand`, `UpdateStatus`, command and event names). |
| `tauri-self-update` | The updater itself, without Tauri; for apps with another framework. |
| `examples/minimal-app` | The smallest Tauri app using the plugin, with a plain HTML UI. |

## Quick start (Tauri v2)

### 1. Dependencies

```toml
# src-tauri/Cargo.toml
[dependencies]
tauri-plugin-self-update = { git = "https://github.com/dfuchss/tauri-self-update", tag = "v0.1.3" }

# the Leptos UI, if you use Leptos
[dependencies]
tauri-self-update-leptos = { git = "https://github.com/dfuchss/tauri-self-update", tag = "v0.1.3" }
```

### 2. Describe the app once and call the helper first

The process may be the swap helper, which has no window and must run before anything else
(also before a single-instance lock):

```rust
use tauri_plugin_self_update::{AppIdentity, Builder, GitHubRepo, helper};

fn app() -> AppIdentity {
    AppIdentity::new("Demo", "demo").bundle_identifier("org.example.demo")
}

fn main() {
    if let Some(exit_code) = helper::run_if_requested(&app()) {
        std::process::exit(exit_code);
    }
    // ... step 3
}
```

The name is shown to the user. The slug becomes part of file names and the helper argument
(ASCII letters, digits, `-`, `_`). The bundle identifier (macOS) must be the `identifier` of
`tauri.conf.json`.

### 3. Register the plugin

```rust
tauri::Builder::default()
    .plugin(Builder::new(app(), GitHubRepo::new("example", "demo")).build())
    .run(tauri::generate_context!())
    .expect("run the app");
```

The plugin takes the running version from the app's package info, starts the updater, sends
every status as the event `self-update://status`, opens release pages in the browser (through
`tauri-plugin-opener`, which it brings along) and starts the helper when the app exits after
the user chose to update.

### 4. Capability

```json
{
  "identifier": "default",
  "windows": ["main"],
  "permissions": ["self-update:default"]
}
```

### 5. UI

With Leptos (the app sets `withGlobalTauri: true`):

```rust
use leptos::prelude::*;
use tauri_self_update_leptos::{Labels, UpdatesSection, provide_update_status};

#[component]
fn Settings() -> impl IntoView {
    provide_update_status();
    view! { <UpdatesSection labels=Labels::english("Demo") /> }
}
```

`UpdatesSection` renders nothing when the app has no updater. A demo page that the app shows
in a real window calls `provide_offline_update_status()` instead: it shows the default status
and `send` does nothing, so the demo never reaches the backend. For an own UI use
`use_update_status() -> ReadSignal<Option<UpdateStatus>>` and `send(UpdateCommand)`. The
section's markup uses the class names `updates-title`, `form`, `frow`, `toggle`, `flabel`,
`fctl`, `hint`, `switch`, `update-state`, `ready`, `update-actions`, `btn`, `primary`, `note`
and `error`; `Labels` holds every text (templates with `{app}`, `{version}`, ...).

Without Leptos, with plain JavaScript (or any UI through `window.__TAURI__`):

```js
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
listen("self-update://status", (event) => render(event.payload));
invoke("plugin:self-update|get_status").then(render); // null: no updater
invoke("plugin:self-update|command", { command: { type: "check_now" } });
```

Commands (`type`): `check_now`, `set_auto_check` (with `enabled`), `apply_update`,
`open_release_page`. Rust UIs use the types of `tauri-self-update-protocol`.

## Configuration reference

All options belong to the plugin `Builder`:

| method | effect | default |
|---|---|---|
| `Builder::new(app, repo)` | the app and the GitHub repository to update from | required |
| `.assets(AssetNaming)` | how release assets are named | the convention below |
| `.data_dir(PathBuf)` | where state and downloads live (`updater.json`, `updates/`) | the app's data directory |
| `.dev_release_dir(Option<PathBuf>)` | releases from a local folder instead of GitHub; a debug build then updates itself. Ignored in release builds (with a warning to the `.log` sink) unless the feature `dev-release-dir` is on | `None` (GitHub) |
| `.log(LogSink)` | receives the updater's log lines | discarded |
| `.on_quit(\|app\| ..)` | quits the app when the user applies an update (run your own shutdown, then end the app) | `app.exit(0)` |
| `.emit_to(label)` | sends status events only to the window with this label | all windows |
| `.manual_checks_only()` | no automatic checks at all, see [below](#manual-checks-only) | automatic checks the user can turn off |

### Manual checks only

An app that may contact GitHub only when the user asks for it opts out of automatic checks:

```rust
Builder::new(app(), repo).manual_checks_only().build()
```

There is no check at startup and no timer, whatever an earlier run stored in `updater.json`, and
`set_auto_check` has no effect. Only `check_now` asks GitHub and downloads a newer release;
`apply_update` installs what it staged, also in a later run, without the network.
`open_release_page` still opens the browser when the user clicks it. The status carries
`manual_checks_only: true`, and `UpdatesSection` then shows no switch for automatic checks; an
own UI should do the same. In the core crate it is `UpdaterConfig::manual_checks_only`.

### Asset names

For the slug `demo`, the default `AssetNaming` expects:

| target | asset |
|---|---|
| macOS `aarch64` / `x86_64` | `demo-macos-arm64.zip` / `demo-macos-x86_64.zip` |
| Linux `AppImage` | `demo-linux-<arch>.AppImage` |
| Linux plain binary | `demo-linux-<arch>` |
| Windows | `demo-windows-<arch>.exe` |

A release without the asset of a machine is only announced there. For other names or
architectures pass `AssetNaming::custom(|target| ...)`: a function from the `Target` (OS,
architecture, packaging) to the asset name, or `None` when the app ships nothing for it.

### Development builds

A debug build never replaces itself and never checks by itself: it asks GitHub only when the
user clicks "Check now", so running the app during development stays offline. With a
`dev_release_dir` it behaves like a release build against that folder.

A release build ignores `dev_release_dir`, writes a warning to the `.log` sink (nowhere
without one) and uses GitHub: releases are not
signed and the folder brings its own checksums, so whoever could set the folder could make the
app install any program. To test a release bundle against a folder, build it with the plugin's
non-default feature `dev-release-dir` (never ship such a build, so never build a release
with `--all-features`):

```toml
[features]
update-testing = ["tauri-plugin-self-update/dev-release-dir"]
```

The rule follows the build profile of the plugin crate (`debug_assertions`), so do not turn on
`debug-assertions` for it in a release profile.

### Trying an update locally

Point `dev_release_dir` at a folder that holds what a release holds (the assets,
`SHA256SUMS`) plus the `release.json` of GitHub's `releases/latest` response. Every download
URL is served from the file named like its last path segment. The example app reads the
folder from `DEMO_DEV_RELEASE_DIR` (honoured in debug builds and with the feature
`dev-release-dir`):

```rust
Builder::new(app(), repo)
    .dev_release_dir(std::env::var_os("DEMO_DEV_RELEASE_DIR").map(PathBuf::from))
    .build()
```

## Releasing

Every release needs the assets named as above and a `SHA256SUMS` file (`sha256sum` output over
them). The tag is `vX.Y.Z` and equals the package version. The macOS asset is a zip of the
`.app` made with `ditto -c -k --keepParent`, whose bundle identifier and
`CFBundleShortVersionString` match the app and the release. [docs/RELEASING.md](docs/RELEASING.md)
has the details and a GitHub Actions workflow to copy.

### Setting up releases with GitHub Actions

1. **Call the shared workflow.** `.github/workflows/release.yml` calls `tauri-build.yml` of
   [dfuchss/actions](https://github.com/dfuchss/actions) with the app's Cargo package, product
   name and bundle identifier; [docs/RELEASING.md](docs/RELEASING.md#github-actions) has the
   caller. It builds macOS, Linux (`AppImage` and plain binary) and Windows; the updater
   replaces whichever Linux variant is running.
2. **Keep the versions in step.** The tag `vX.Y.Z`, the Cargo version and the bundle version
   (`tauri.conf.json` `version`, or none so Tauri takes the Cargo version) must all match. The
   workflow's `version` job refuses a tag that differs, and the macOS job checks the built
   bundle.
3. **Let the workflow publish.** The calling job needs `contents: write`; grant it to that job
   alone, so the repository's default token permissions can stay read-only.
   No secrets are needed beyond the built-in `GITHUB_TOKEN`.
4. **Make the repository public.** The updater asks the GitHub API without a token
   (`/repos/<owner>/<repo>/releases/latest`). It cannot see private repositories, and it shares
   GitHub's limit of 60 unauthenticated requests per hour per IP, which a check every few hours
   stays far below.
5. **Release.** Bump the version, commit, then push a tag:

   ```sh
   git tag -s v1.2.0 -m "Release 1.2.0"
   git push origin v1.2.0
   ```

   The workflow builds every platform, writes `SHA256SUMS` over all assets and creates the
   release as *latest*. Apps pick it up at their next check.

What the updater sees: only the release GitHub marks as **latest**. Drafts and pre-releases are
never offered, so you can stage a release as a draft or pre-release and promote it once it is
tested. A release without `SHA256SUMS`, or without a line for this machine's asset, is refused
with a message in the UI.

## Limitations

- Releases are unsigned. The checksum file guards against broken or swapped downloads, not
  against a compromised release.
- macOS: the app updates itself only from `/Applications` or `~/Applications`.
- Linux: only as an `AppImage` or the plain program, in a folder the user may write to.
- Windows: only as the single downloaded executable (no installer), in a folder the user may
  write to.
- Downgrades never happen: only a release newer than the running version is offered.
- Pre-release versions (`1.0.0-rc.1`) turn the updater off in that build; only `x86_64` and
  `aarch64` have default asset names.

## Use without Tauri (core crate)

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
        automatic_checks: !cfg!(debug_assertions),
        manual_checks_only: false,
    };
    let source = Box::new(GitHubSource::new(&app(), version));
    let updater = Updater::new(config, source, Arc::new(|_line| {}), Arc::new(|_status| {}));
    updater.start().expect("updater thread");
    // Forward the UI's UpdateCommands to `updater.handle(..)` and carry out the returned
    // UpdaterAction; call `updater.launch_pending_helper()` when the app exits.
}
```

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
