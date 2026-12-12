# Adding self-update to a Tauri v2 app

The example in [`examples/minimal-app`](../examples/minimal-app) shows all steps in a runnable
app. Replace `v0.1.0` by the tag you want.

## 1. Dependencies

Backend (`src-tauri/Cargo.toml`); the plugin re-exports `AppIdentity`, `GitHubRepo`,
`AssetNaming` and `helper`, so this is the only crate needed:

```toml
[dependencies]
tauri-plugin-self-update = { git = "https://github.com/dfuchss/tauri-self-update", tag = "v0.1.0" }
```

Leptos UI (csr, `withGlobalTauri: true`; compiles to `wasm32-unknown-unknown`):

```toml
[dependencies]
tauri-self-update-leptos = { git = "https://github.com/dfuchss/tauri-self-update", tag = "v0.1.0" }
```

An app with another UI uses `tauri-self-update-protocol` (serde types and names) or plain
JavaScript, see step 5.

## 2. Describe the app once, call the helper first

The swap helper is the installed app started with `--<slug>-apply-update`. It must run before
anything else (no window, no single-instance lock):

```rust
use tauri_plugin_self_update::{AppIdentity, Builder, GitHubRepo, helper};

fn app() -> AppIdentity {
    AppIdentity::new("Demo", "demo").bundle_identifier("org.example.demo")
}

fn main() {
    if let Some(exit_code) = helper::run_if_requested(&app()) {
        std::process::exit(exit_code);
    }
    // ... build the Tauri app, step 3
}
```

The slug becomes part of file names and arguments (letters, digits, `-`, `_`). The bundle
identifier (needed on macOS) must be the `identifier` of `tauri.conf.json`.

## 3. Register the plugin

```rust
tauri::Builder::default()
    .plugin(
        Builder::new(app(), GitHubRepo::new("example", "demo"))
            // optional:
            // .assets(AssetNaming::custom(..))      other asset names
            // .data_dir(path)                       default: the app's data directory
            // .dev_release_dir(Some(path))          local releases, debug builds update too
            // .log(Arc::new(|line| ..))             the updater's log lines
            // .on_quit(|app| ..)                    own shutdown instead of app.exit(0)
            // .emit_to("main")                      status to one window only
            .build(),
    )
    .run(tauri::generate_context!())
    .expect("run the app");
```

The plugin takes the running version from the app's package info, starts the updater, sends
every status as the event `self-update://status` and, when the app exits after the user chose
"update", starts the helper. It opens release pages with `tauri-plugin-opener`'s functions;
the app does not need to register that plugin.

## 4. Capability

`src-tauri/capabilities/default.json`:

```json
{
  "identifier": "default",
  "windows": ["main"],
  "permissions": ["self-update:default"]
}
```

## 5. UI

### Leptos

```rust
use leptos::prelude::*;
use tauri_self_update_leptos::{Labels, UpdatesSection, provide_update_status};

#[component]
fn Settings() -> impl IntoView {
    provide_update_status();
    view! { <UpdatesSection labels=Labels::english("Demo") /> }
}
```

`use_update_status()` gives the `ReadSignal<Option<UpdateStatus>>` and `send(UpdateCommand)`
sends commands, for an own UI. `UpdatesSection` renders nothing when the app has no updater.
Its markup uses the class names `updates-title`, `form`, `frow`, `toggle`, `flabel`, `fctl`,
`hint`, `switch`, `update-state`, `ready`, `update-actions`, `btn`, `primary`, `note`, `error`.

### Plain JavaScript

```js
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
listen("self-update://status", (event) => render(event.payload));
invoke("plugin:self-update|get_status").then(render); // null: no updater
invoke("plugin:self-update|command", { command: { type: "check_now" } });
```

Commands: `check_now`, `set_auto_check` (`enabled`), `apply_update`, `open_release_page`.

## 6. Publish releases

See [RELEASING.md](RELEASING.md): asset names, `SHA256SUMS`, macOS bundle, tags.
