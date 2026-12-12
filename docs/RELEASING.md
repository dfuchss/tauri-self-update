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

## GitHub Actions example

Builds on a version tag and publishes the assets with `SHA256SUMS`. Adapt the `env` block;
`PACKAGE` is the Cargo package (and so the binary) of the app, `APP_DIR` the folder of its
`tauri.conf.json`. It uses the Tauri CLI and assumes the frontend builds with
`beforeBuildCommand`.

```yaml
name: release

on:
  push:
    tags: ['v*']

permissions:
  contents: read

env:
  PACKAGE: demo
  APP_SLUG: demo
  APP_NAME: Demo
  BUNDLE_ID: org.example.demo
  APP_DIR: src-tauri

jobs:
  version:
    name: Check version
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
      - name: Tag matches the Cargo version
        run: |
          version="$(cargo metadata --no-deps --format-version 1 | jq -r --arg p "$PACKAGE" '.packages[] | select(.name == $p) | .version')"
          if [ "v${version}" != "${GITHUB_REF_NAME}" ]; then
            echo "::error::Tag ${GITHUB_REF_NAME} does not match the Cargo version ${version}"
            exit 1
          fi

  build-macos:
    name: Build macOS ${{ matrix.arch }}
    needs: version
    runs-on: macos-latest
    strategy:
      matrix:
        include:
          - target: aarch64-apple-darwin
            arch: arm64
          - target: x86_64-apple-darwin
            arch: x86_64
    steps:
      - uses: actions/checkout@v7
      - name: Install Rust
        run: |
          rustup toolchain install stable --profile minimal
          rustup default stable
          rustup target add ${{ matrix.target }}
      - uses: Swatinem/rust-cache@v2
        with:
          key: ${{ matrix.target }}
      - run: cargo install tauri-cli --version '^2' --locked
      - name: Build the app bundle
        working-directory: ${{ env.APP_DIR }}
        run: cargo tauri build --target ${{ matrix.target }} --bundles app
      - name: Check and zip the bundle
        run: |
          app="target/${{ matrix.target }}/release/bundle/macos/${APP_NAME}.app"
          plist="$app/Contents/Info.plist"
          bundle_version="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$plist")"
          bundle_id="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$plist")"
          if [ "v${bundle_version}" != "${GITHUB_REF_NAME}" ] || [ "${bundle_id}" != "${BUNDLE_ID}" ]; then
            echo "::error::Bundle ${bundle_id} ${bundle_version} does not match ${GITHUB_REF_NAME}"
            exit 1
          fi
          mkdir dist
          # ditto keeps the bundle structure, modes and symbolic links.
          ditto -c -k --keepParent "$app" "dist/${APP_SLUG}-macos-${{ matrix.arch }}.zip"
      - uses: actions/upload-artifact@v7
        with:
          name: ${{ env.APP_SLUG }}-macos-${{ matrix.arch }}
          path: dist/${{ env.APP_SLUG }}-macos-${{ matrix.arch }}.zip
          if-no-files-found: error

  build-linux:
    name: Build Linux ${{ matrix.arch }}
    needs: version
    # The AppImage bundles the runner's WebKitGTK and GTK, the plain binary links the system's;
    # both need at least the runner's glibc, so pin the oldest Ubuntu you support.
    runs-on: ${{ matrix.runner }}
    strategy:
      matrix:
        include:
          - arch: x86_64
            runner: ubuntu-24.04
          - arch: aarch64
            runner: ubuntu-24.04-arm
    steps:
      - uses: actions/checkout@v7
      - name: Install system packages
        run: |
          sudo apt-get update
          sudo apt-get install -y --no-install-recommends libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev patchelf file
      - name: Install Rust
        run: |
          rustup toolchain install stable --profile minimal
          rustup default stable
      - uses: Swatinem/rust-cache@v2
        with:
          key: ${{ matrix.arch }}-unknown-linux-gnu
      - run: cargo install tauri-cli --version '^2' --locked
      - name: Build the AppImage
        working-directory: ${{ env.APP_DIR }}
        run: cargo tauri build --bundles appimage
      - name: Rename the AppImage and the binary
        run: |
          mkdir dist
          # The plain binary of the same build; it uses the system's WebKitGTK and GTK.
          install -m 755 "target/release/${PACKAGE}" "dist/${APP_SLUG}-linux-${{ matrix.arch }}"
          built_images=(target/release/bundle/appimage/*.AppImage)
          mv "${built_images[0]}" "dist/${APP_SLUG}-linux-${{ matrix.arch }}.AppImage"
          chmod 755 "dist/${APP_SLUG}-linux-${{ matrix.arch }}.AppImage"
      - uses: actions/upload-artifact@v7
        with:
          name: ${{ env.APP_SLUG }}-linux-${{ matrix.arch }}
          path: |
            dist/${{ env.APP_SLUG }}-linux-${{ matrix.arch }}
            dist/${{ env.APP_SLUG }}-linux-${{ matrix.arch }}.AppImage
          if-no-files-found: error

  build-windows:
    name: Build Windows x86_64
    needs: version
    runs-on: windows-latest
    defaults:
      run:
        shell: bash
    steps:
      - uses: actions/checkout@v7
      - name: Install Rust
        run: |
          rustup toolchain install stable --profile minimal
          rustup default stable
      - uses: Swatinem/rust-cache@v2
        with:
          key: x86_64-pc-windows-msvc
      - run: cargo install tauri-cli --version '^2' --locked
      # Only the executable: the app ships on Windows as one portable file that updates itself.
      - name: Build the executable
        working-directory: ${{ env.APP_DIR }}
        run: cargo tauri build --no-bundle
      - name: Rename the executable
        run: |
          mkdir dist
          mv "target/release/${PACKAGE}.exe" "dist/${APP_SLUG}-windows-x86_64.exe"
      - uses: actions/upload-artifact@v7
        with:
          name: ${{ env.APP_SLUG }}-windows-x86_64
          path: dist/${{ env.APP_SLUG }}-windows-x86_64.exe
          if-no-files-found: error

  release:
    name: Publish release
    needs: [build-macos, build-linux, build-windows]
    runs-on: ubuntu-latest
    permissions:
      contents: write
    steps:
      - uses: actions/checkout@v7
      - uses: actions/download-artifact@v8
        with:
          path: dist
          merge-multiple: true
      - name: Write checksums
        working-directory: dist
        run: |
          sha256sum "${APP_SLUG}"-* > SHA256SUMS
          cat SHA256SUMS
      - name: Create the GitHub Release
        env:
          GH_TOKEN: ${{ secrets.GITHUB_TOKEN }}
        run: |
          gh release create "${GITHUB_REF_NAME}" dist/* \
            --repo "${GITHUB_REPOSITORY}" \
            --title "${APP_NAME} ${GITHUB_REF_NAME#v}" \
            --generate-notes \
            --verify-tag \
            --latest
```

## Trying an update by hand

Set a `dev_release_dir` on the plugin builder (the example app reads `DEMO_DEV_RELEASE_DIR`).
The folder holds what a release holds, plus the `release.json` of the GitHub API's
`releases/latest` (`tag_name`, `html_url` and `assets` with `name`, `browser_download_url`,
`size`); every download URL is served from the file named like its last path segment. A
debug build then updates itself, so a newer build of the app can be offered to an older one.
