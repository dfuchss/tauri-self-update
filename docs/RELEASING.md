# Releasing an app that updates itself

The updater reads `releases/latest` of the GitHub repository (drafts and pre-releases are
ignored), compares the tag with the running version, and downloads the asset for the running
machine. Every release therefore has to contain the right files, named the right way.

## What a release contains

For an app with the slug `demo` (see `AppIdentity::new(name, slug)`), with the default
`AssetNaming`:

| platform | asset | content |
|---|---|---|
| macOS Apple silicon | `demo-macos-arm64.zip` | zip of `Demo.app` |
| macOS Intel | `demo-macos-x86_64.zip` | zip of `Demo.app` |
| Linux, AppImage | `demo-linux-x86_64.AppImage`, `demo-linux-aarch64.AppImage` | the `AppImage`, executable |
| Linux, plain binary | `demo-linux-x86_64`, `demo-linux-aarch64` | the program, executable |
| Windows | `demo-windows-x86_64.exe`, `demo-windows-aarch64.exe` | the portable executable |
| all | `SHA256SUMS` | checksums of all of the above |

An app ships only what it supports: a release without the asset of a machine is merely
announced there ("update available"), not installed. Other names or architectures: pass
`AssetNaming::custom(..)` to the plugin builder.

Which Linux asset is used depends on how the running app was started: as an `AppImage` it is
replaced by the `AppImage` asset, as a plain program by the plain binary. Windows apps update
as the downloaded `.exe` itself (no installer).

### `SHA256SUMS`

The output of `sha256sum` over the assets, one `<hex digest>  <file name>` line each, without
directories:

```
3b4c...e1  demo-linux-aarch64
9f0a...72  demo-linux-aarch64.AppImage
...
```

A release without `SHA256SUMS`, or without an entry for the asset, is not installed.

### macOS bundle

- Zip the bundle with `ditto -c -k --keepParent Demo.app demo-macos-arm64.zip`. Unlike `zip`,
  `ditto` keeps the structure, modes and symbolic links of the bundle.
- `CFBundleIdentifier` must equal the `bundle_identifier` of the app's `AppIdentity`, and
  `CFBundleShortVersionString` must be the release version (without `v`); anything else is
  refused. Tauri writes both from `identifier` and `version` of `tauri.conf.json` (or the
  Cargo version when `version` is left out of it).
- The app updates itself only when installed in `/Applications` or `~/Applications`.

### Version and tag

The tag is `vX.Y.Z` and equals the package version of the app (`X.Y.Z`). Pre-release versions
(`1.0.0-rc.1`) turn the updater off in that build.

## GitHub Actions

The reusable workflow `tauri-build.yml` of [dfuchss/actions](https://github.com/dfuchss/actions)
builds exactly the assets above, checks the tag against the Cargo version and the macOS bundle
against the bundle identifier, writes `SHA256SUMS` and publishes the release. Its
[documentation](https://github.com/dfuchss/actions/wiki/Tauri-Workflows) lists every input. A
caller is all an app needs:

```yaml
name: release

on:
  push:
    tags: ['v*']
  workflow_dispatch:

permissions:
  contents: read

jobs:
  release:
    uses: dfuchss/actions/.github/workflows/tauri-build.yml@main
    permissions:
      contents: write
    with:
      package: demo
      app-name: Demo
      bundle-id: org.example.demo
      publish: ${{ github.event_name == 'push' }}
```

A tag push publishes the release; a manual run is a dry run that keeps the files and the notes
as a workflow artifact. The workflow expects the toolchain in `rust-toolchain.toml`, a
`CHANGELOG.md` section for the version and `.github/release-install.md` for the download part
of the notes. An app with another build setup can follow the workflow's steps as a reference:
what matters to the updater is only the contract above.

## Trying an update by hand

Set a `dev_release_dir` on the plugin builder (the example app reads `DEMO_DEV_RELEASE_DIR`).
The folder holds what a release holds, plus the `release.json` of the GitHub API's
`releases/latest` (`tag_name`, `html_url` and `assets` with `name`, `browser_download_url`,
`size`); every download URL is served from the file named like its last path segment. A
debug build then updates itself, so a newer build of the app can be offered to an older one.

Only a debug build honours the folder. A release build ignores it (with a warning to the `.log` sink) and asks
GitHub, unless it is built with the plugin's feature `dev-release-dir`, which is for testing a
release bundle and must never be on in a shipped build (so never build a release with `--all-features`;releases are not signed, so the folder
could hand the app any program).
