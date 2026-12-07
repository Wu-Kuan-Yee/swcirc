# Platform support and build guide

`swcirc` is a dependency-free Rust core (`crates/swcirc-core`) with several
front ends around it:

| Product | Sources | Best for |
| --- | --- | --- |
| Native CLI | `crates/swcirc-cli` | scripting, batch synthesis, every Rust target |
| Browser application | `crates/swcirc-wasm` + `web/` | any modern browser or WebView, static hosting |
| Desktop application | `app/src-tauri` (Tauri 2) | Windows, macOS, Linux installers |
| Mobile application | `app/src-tauri/gen/android`, `app/src-tauri/gen/apple` | Android APK, iOS app |
| HarmonyOS NEXT application | `app/harmony` (ArkWeb) | HarmonyOS 5+/6 devices |

All products share the same engine and the same static web UI (or, for the CLI,
the same JSON netlist and text/SPICE outputs documented in
[netlist-format.md](netlist-format.md)). Nothing requires a server: synthesis
runs locally in every case.

Build helpers live in [`scripts/`](../scripts/README.md); every command below
works from the repository root.

---

## 1. Support matrix

### 1.1 Native CLI (`swcirc`)

The CLI is plain Rust with no external crates, so it builds anywhere the Rust
toolchain and its standard library are available. `rustup target add <target>`
installs the standard library for cross builds; no C toolchain is needed for
`swcirc-core` itself but a linker is needed for the executable.

**Tier 1 (guaranteed, host tools included)**

| Platform | Target triple | Notes |
| --- | --- | --- |
| Linux x86_64 (glibc) | `x86_64-unknown-linux-gnu` | default on most distributions |
| Linux aarch64 (glibc) | `aarch64-unknown-linux-gnu` | |
| macOS x86_64 | `x86_64-apple-darwin` | Intel Macs |
| macOS aarch64 | `aarch64-apple-darwin` | Apple silicon |
| Windows x86_64 MSVC | `x86_64-pc-windows-msvc` | Visual Studio Build Tools |
| Windows i686 MSVC | `i686-pc-windows-msvc` | |

**Tier 2 (built from this repository, standard library shipped by rustup)**

| Platform | Target triples |
| --- | --- |
| Linux glibc | `aarch64-unknown-linux-gnu`, `armv7-unknown-linux-gnueabihf`, `arm-unknown-linux-gnueabihf`, `riscv64gc-unknown-linux-gnu`, `loongarch64-unknown-linux-gnu`, `powerpc64le-unknown-linux-gnu`, `powerpc64-unknown-linux-gnu`, `s390x-unknown-linux-gnu`, `i686-unknown-linux-gnu` |
| Linux musl (static) | `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl`, `armv7-unknown-linux-musleabihf`, `riscv64gc-unknown-linux-musl`, `loongarch64-unknown-linux-musl`, `powerpc64le-unknown-linux-musl` |
| Windows | `aarch64-pc-windows-msvc`, `x86_64-pc-windows-gnu`, `i686-pc-windows-gnu`, `x86_64-pc-windows-gnullvm`, `aarch64-pc-windows-gnullvm` |
| FreeBSD | `x86_64-unknown-freebsd`, `aarch64-unknown-freebsd`, `i686-unknown-freebsd` |
| NetBSD | `x86_64-unknown-netbsd`, `aarch64-unknown-netbsd` |
| OpenBSD | no official target (Tier 3): build natively on OpenBSD with its `lang/rust` package; see [2.7](#27-openbsd-and-other-tier-3-platforms) |
| Solaris | `x86_64-pc-solaris`, `sparcv9-sun-solaris` |
| illumos | `x86_64-unknown-illumos` |
| Android | `aarch64-linux-android`, `armv7-linux-androideabi`, `i686-linux-android`, `x86_64-linux-android` (NDK linker required) |
| iOS | `aarch64-apple-ios`, `aarch64-apple-ios-sim`, `x86_64-apple-ios` |
| WebAssembly / WASI | `wasm32-unknown-unknown`, `wasm32-wasip1`, `wasm32-wasip2` |
| Embedded | `thumbv7em-none-eabi`, `thumbv8m.main-none-eabi`, `riscv32imac-unknown-none-elf`, ... using `swcirc-core` as a library |

Current CI additionally runs `cargo check` for a representative slice of this
matrix (see `.github/workflows/ci.yml`); the full matrix can be extended one
target at a time without touching the source.

### 1.2 Browser application

Requires a WebAssembly engine and ES2020 modules:

- Chrome / Chromium / Edge 90+, Firefox 90+, Safari 15+ (desktop and mobile),
  Android System WebView 90+, iOS WKWebView 15+.
- HarmonyOS ArkWeb (the HarmonyOS application uses it), Windows WebView2,
  macOS WKWebView, Linux WebKitGTK — these are what the packaged applications
  use.
- Any static file host: GitHub Pages, S3/CloudFront, Netlify, Cloudflare
  Pages, nginx, Caddy, `python3 -m http.server`. **No server-side logic, no
  database, no network calls at runtime.**

See [section 3](#3-browser-application-static-hosting) for build and hosting
commands.

### 1.3 Packaged applications

| Package | Host requirements | Signing needed to distribute |
| --- | --- | --- |
| macOS `.app` / `.dmg` | Xcode command line tools | Developer ID + notarisation for distribution; unsigned runs locally after approval |
| Windows `.msi` / NSIS `.exe` | MSVC build tools, WebView2 runtime | Authenticode certificate for distribution; unsigned shows SmartScreen |
| Linux `.deb` / `.rpm` / `.AppImage` | WebKitGTK 4.1, GTK 3 | none (packages are unsigned by default) |
| Android `.apk` | JDK 17+, Android SDK, NDK | keystore for release APKs; debug APKs are debug-signed |
| iOS `.app` / `.ipa` | macOS, Xcode, CocoaPods | Apple Developer team + provisioning profile for device/IPA builds; simulator builds need none |
| HarmonyOS NEXT `.hap` | DevEco Studio 6.x + HarmonyOS SDK | Huawei signing profile (`.p12`, `.cer`, `.p7b`); the CLI build is unsigned without one |

The committed platform projects (`app/src-tauri/gen/android`,
`app/src-tauri/gen/apple`, `app/harmony`) never contain signing material:
keystores, certificates, provisioning profiles and `local.properties` are
git-ignored and must stay local.

---

## 2. Native CLI

### 2.1 Host build

```sh
# Rust 1.75 or newer (stable recommended)
cargo build --release -p swcirc-cli
./target/release/swcirc examples/full_adder.swcirc
./target/release/swcirc --format json examples/half_adder.swcirc
```

or use the helper, which checks the toolchain and prints the artifact path:

```sh
./scripts/build-cli.sh
```

### 2.2 Cross-compilation

Standard-library-only cross builds (no C code except the linker):

```sh
rustup target add aarch64-unknown-linux-gnu
cargo build --release -p swcirc-cli --target aarch64-unknown-linux-gnu
# target/aarch64-unknown-linux-gnu/release/swcirc
```

For distribution, prefer static musl binaries. [`cargo-zigbuild`](https://github.com/rust-cross/cargo-zigbuild)
bundles a linker that does not need a cross C toolchain:

```sh
cargo install cargo-zigbuild
rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl
cargo zigbuild --release -p swcirc-cli --target x86_64-unknown-linux-musl
cargo zigbuild --release -p swcirc-cli --target aarch64-unknown-linux-musl
```

[`cross`](https://github.com/cross-rs/cross) provides containerised toolchains
for targets whose linkers are awkward to install (Docker required):

```sh
cargo install cross
cross build --release -p swcirc-cli --target riscv64gc-unknown-linux-gnu
cross build --release -p swcirc-cli --target powerpc64le-unknown-linux-gnu
cross build --release -p swcirc-cli --target s390x-unknown-linux-gnu
```

macOS universal binary:

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo build --release -p swcirc-cli --target aarch64-apple-darwin
cargo build --release -p swcirc-cli --target x86_64-apple-darwin
lipo -create -output swcirc \
  target/aarch64-apple-darwin/release/swcirc \
  target/x86_64-apple-darwin/release/swcirc
```

Windows GNU tools need the MinGW-w64 linker; MSVC targets need the Visual
Studio Build Tools (`x86_64-pc-windows-msvc` is the default when building on
Windows). On Linux, `-gnu` binaries link against the host glibc; build on the
oldest glibc you must support or use musl.

### 2.3 Android CLI

```sh
export NDK_HOME="$HOME/Library/Android/sdk/ndk/27.0.12077973"   # macOS
export NDK_HOME="$HOME/Android/Sdk/ndk/27.0.12077973"           # Linux
rustup target add aarch64-linux-android
cargo build --release -p swcirc-cli --target aarch64-linux-android
adb push target/aarch64-linux-android/release/swcirc /data/local/tmp/
adb shell /data/local/tmp/swcirc --format json < design.swcirc
```

The linker is chosen automatically by the Android target support when
`NDK_HOME` is set. (`cargo-ndk` also works: `cargo ndk -t arm64-v8a build
--release -p swcirc-cli`.)

### 2.4 iOS CLI

`cargo build --release -p swcirc-cli --target aarch64-apple-ios` produces a
binary but iOS has no supported way to launch arbitrary console tools; use the
iOS application (`crates/swcirc-core` linked into an app) instead. The target
is useful for `cargo check`/library builds.

### 2.5 WebAssembly / WASI

```sh
rustup target add wasm32-wasip1
cargo build --release -p swcirc-cli --target wasm32-wasip1
wasmtime run --dir . target/wasm32-wasip1/release/swcirc.wasm examples/half_adder.swcirc
```

WASI sandboxes the filesystem: pass `--dir` (or `--mapdir`) to grant access to
the directory with the design files. `wasm32-unknown-unknown` has no
filesystem, which is why the browser engine exposes the C ABI from
[wasm-abi.md](wasm-abi.md) instead.

### 2.6 Embedded / bare-metal use of `swcirc-core`

The core crate is `no_std` capable and has no dependencies:

```toml
[dependencies]
swcirc-core = { path = "../swcirc/crates/swcirc-core", default-features = false }
```

Build it for the target of the microcontroller with `cargo build --release
--target thumbv7em-none-eabi` and drive it from firmware. Whether `alloc` is
available depends on the feature set chosen when the engine is compiled into
firmware; the CLI and wasm crates are the std-enabled front ends.

### 2.7 OpenBSD and other Tier 3 platforms

Rust does not ship standard-library builds for Tier 3 targets such as
`x86_64-unknown-openbsd`. Two supported options:

1. Build **natively on the platform** using the Rust packaged by the operating
   system (OpenBSD `lang/rust`, pkgsrc `lang/rust`), then
   `cargo build --release -p swcirc-cli`.
2. Use a custom target specification JSON plus a nightly toolchain built with
   `-Z build-std`:

   ```sh
   rustup toolchain install nightly
   cargo +nightly build -Z build-std=std,panic_abort \
     --target ./x86_64-unknown-openbsd.json -p swcirc-cli
   ```

Targets for which rustup has no std archive (for example `sparcv9-sun-solaris`
on a non-Solaris host) follow the same pattern or require the platform's own
toolchain.

---

## 3. Browser application (static hosting)

### 3.1 Build

```sh
./scripts/build-web.sh
# equivalent: ./scripts/build-wasm.sh && pnpm --dir web install --frozen-lockfile && pnpm --dir web build
```

Artifacts:

- `web/public/swcirc.wasm` — the engine module built by `./scripts/build-wasm.sh`
- `web/dist/` — the complete static application (`index.html`, JS/CSS assets,
  `swcirc.wasm`, icons)

The WebAssembly module has **no imports** and is documented in
[wasm-abi.md](wasm-abi.md); the front end loads it with `fetch` +
`WebAssembly.instantiateStreaming` and falls back to `instantiate(bytes)`.

### 3.2 Serve it

```sh
python3 -m http.server -d web/dist 8000        # http://localhost:8000
# or
npx --yes serve web/dist
# or any static host, e.g. nginx:
#   root /srv/swcirc; index index.html; types { application/wasm wasm; }
```

Requirements:

- serve over HTTP(S) (or an embedded WebView scheme), not `file://`: ES modules
  are blocked by CORS on `file://` in most browsers;
- serve `.wasm` with `Content-Type: application/wasm` for streaming
  instantiation (the loader falls back to array-buffer instantiation when the
  MIME type is wrong, so this is an optimisation, not a hard requirement);
- no server-side headers or redirects are required; `vite.config.ts` uses
  `base: "./"`, so the build can be hosted under any sub-path.

### 3.3 Embedded WebView / offline variants

For WebViews that cannot fetch a sibling `.wasm` file (HarmonyOS ArkWeb
rawfile pages, some `file://` hosts), build the standalone variant:

```sh
./scripts/build-standalone-web.sh   # web/dist-standalone/
```

It copies `web/dist`, replaces `swcirc.wasm` with
`swcirc-wasm-inline.js` (which defines `globalThis.__SWCIRC_WASM_BASE64__`,
decoded and instantiated from bytes by the front end) and references it from
`index.html`. Size grows by ~33 % (base64), which is the price of having no
second request.

Offline / PWA: the application is fully client-side and makes no network
requests after loading, so it works offline in any host that caches the files
or ships them locally. No service worker or web app manifest is installed by
default; if installable-PWA behaviour is wanted, add a service worker and
manifest to `web/` (front end) — no Rust changes are needed.

---

## 4. Desktop application (Tauri 2)

### 4.1 Prerequisites

- Rust 1.77.2+ (Tauri 2 minimum; newer is fine)
- Node.js 18+ (only to run the Tauri CLI through `npx`, or install it with
  `cargo install tauri-cli --version '^2'`)
- **Linux**: `build-essential curl wget file libssl-dev libwebkit2gtk-4.1-dev
  libayatana-appindicator3-dev librsvg2-dev libxdo-dev patchelf`; add `rpm`
  for `.rpm` bundles and network access for AppImage tooling/NSIS/WiX
- **macOS**: Xcode command line tools (`xcode-select --install`)
- **Windows**: MSVC build tools ("Desktop development with C++"), WebView2
  runtime (preinstalled on Windows 11); NSIS/WiX are downloaded by the bundler
  on first use (network needed)
- The web application must be built first (`web/dist`), because Tauri embeds it
  into the executable

### 4.2 Build

```sh
./scripts/build-desktop.sh                    # web build + all native bundles
./scripts/build-desktop.sh --bundles app      # macOS .app only (fast)
cd app && npx --yes @tauri-apps/cli@2 build   # direct invocation
```

The Tauri configuration lives in `app/src-tauri/tauri.conf.json`:

- product name `swcirc`, identifier `dev.swcirc.app`, version `0.1.0`
- `frontendDist`: `../../web/dist`, `devUrl`: `http://localhost:5173`
- empty `beforeBuildCommand` / `beforeDevCommand`: the helper scripts (and CI)
  build the web application first
- window 1200×800, minimum 480×360, resizable
- targets `all`, i.e. all bundle formats of the host platform

Tauri prints a recommendation warning because the required identifier
`dev.swcirc.app` ends with `.app`; it is intentional and does not affect the
build. The macOS build embeds `web/dist` into the executable, so the application
works offline without the `web/` directory at runtime.

Artifacts by platform:

| Platform | Artifact path |
| --- | --- |
| macOS | `app/src-tauri/target/release/bundle/macos/swcirc.app`, `.../dmg/swcirc_0.1.0_<arch>.dmg` |
| Windows | `app/src-tauri/target/release/bundle/msi/swcirc_0.1.0_x64_en-US.msi`, `.../nsis/swcirc_0.1.0_x64-setup.exe` |
| Linux | `app/src-tauri/target/release/bundle/deb/swcirc_0.1.0_amd64.deb`, `.../rpm/swcirc-0.1.0-1.x86_64.rpm`, `.../appimage/swcirc_0.1.0_amd64.AppImage` |

Development loop (Vite dev server + native window):

```sh
pnpm --dir web dev                 # terminal 1, http://localhost:5173
cd app && npx --yes @tauri-apps/cli@2 dev   # terminal 2
```

### 4.3 Signing and distribution

Nothing in the repository contains signing identities or secrets.

- **macOS**: distribution requires a Developer ID Application certificate and
  notarisation. Provide the certificate to the bundler with the standard Apple
  environment variables (`APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`,
  `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID`, or an
  App Store Connect API key via `APPLE_API_KEY`/`APPLE_API_ISSUER`). Unsigned
  builds run locally after the Gatekeeper warning, and the ad-hoc signature
  Tauri applies is enough for local testing.
- **Windows**: sign the `.msi`/`.exe` with `signtool` and an Authenticode
  certificate (`bundle.windows.certificateThumbprint` /
  `bundle.windows.digestAlgorithm` or a CI signing step). Unsigned installers
  trigger SmartScreen.
- **Linux**: `.deb`/`.rpm`/AppImage are unsigned by default; package
  repositories sign their own metadata.

### 4.4 Icons and generated platform projects

The icon set is generated from the square vector source
`app/icons/swcirc-icon.svg`:

```sh
cd app
npx --yes @tauri-apps/cli@2 icon icons/swcirc-icon.svg --output src-tauri/icons
```

This writes the desktop icons (`icon.icns`, `icon.ico`, PNG sizes), the iOS
`AppIcon` set and the Android `mipmap-*` launchers. The generated files are
committed; regenerating them is only needed when the source icon changes. The
web favicons (`web/public/icon-*.png`, `favicon.png`, `apple-touch-icon.png`)
and the HarmonyOS launcher icons are generated from the same source and must be
refreshed alongside the Tauri icons; the generated Android/iOS projects under
`app/src-tauri/gen` are committed copies as well.

The Android project (`app/src-tauri/gen/android`) and the iOS project
(`app/src-tauri/gen/apple`, generated with `xcodegen` and CocoaPods) are
committed so that a clean checkout can be built without re-running
`tauri android init` / `tauri ios init`:

```sh
cd app
npx --yes @tauri-apps/cli@2 android init --ci
npx --yes @tauri-apps/cli@2 ios init --ci
```

Both are portable (relative paths only). Machine-specific files such as
`gen/android/local.properties`, `gen/apple/Pods/`, `Podfile.lock` and Xcode
user data are git-ignored.

> `app/src-tauri` is its own cargo workspace (an empty `[workspace]` table in
> its `Cargo.toml`), so the Tauri dependency tree is built by the Tauri CLI and
> is not part of `cargo build --workspace` at the repository root.
> `app/package.json` installs the Tauri CLI as a development dependency so the
> generated Xcode and Gradle build phases can invoke it locally; it has no
> runtime dependencies and its lock file is committed.

---

## 5. Android application

### 5.1 Prerequisites

- JDK 17 or newer (`JAVA_HOME`)
- Android SDK (`ANDROID_HOME`) with:
  - platform **36** (`sdkmanager "platforms;android-36"`) — the version pinned
    by the generated Gradle project (`compileSdk = 36`); edit the generated
    Gradle file if you need a different platform
  - build-tools and platform-tools
  - NDK **27 or newer** (`NDK_HOME`)
- Network access on the first build: the Gradle wrapper downloads its Gradle
  distribution (9.9.3) and the Android Gradle Plugin dependencies
- Rust targets: `aarch64-linux-android`, `armv7-linux-androideabi`,
  `i686-linux-android`, `x86_64-linux-android`
- The web application built (`web/dist`)

```sh
export ANDROID_HOME="$HOME/Library/Android/sdk"        # macOS default
export NDK_HOME="$ANDROID_HOME/ndk/27.0.12077973"
export JAVA_HOME=$(/usr/libexec/java_home)             # macOS
```

`./scripts/build-android.sh` detects the SDK, NDK, JDK and Rust targets
automatically (each can be overridden through the environment variables above).

A reference build of the committed project produces
`dist/swcirc-0.1.0-app-universal-debug.apk`, which is debug-signed and can be
installed with `adb install -r`. Release APKs require a signing keystore
(section 5.5).

### 5.2 Build

```sh
./scripts/build-android.sh                 # release APK (needs signing config)
./scripts/build-android.sh --debug         # debug-signed APK, installable now
./scripts/build-android.sh --split-per-abi # one APK per ABI
```

Direct invocation:

```sh
cd app
npx --yes @tauri-apps/cli@2 android build --apk                # release
npx --yes @tauri-apps/cli@2 android build --apk --debug        # debug
npx --yes @tauri-apps/cli@2 android build --aab                # Play Store bundle
```

Artifacts land in
`app/src-tauri/gen/android/app/build/outputs/apk/...` (and
`.../aab/...`); the helper copies the newest APK to `dist/`.

### 5.3 Signing

Android requires every installed APK to be signed. Debug builds are signed
automatically with the standard debug keystore, so `--debug` works without any
setup and is what CI produces without secrets.

For release builds, create a keystore (never commit it):

```sh
keytool -genkey -v -keystore swcirc-release.jks -keyalg RSA \
  -keysize 2048 -validity 10000 -alias swcirc
```

Then configure the generated Gradle project locally by creating
`app/src-tauri/gen/android/keystore.properties` (git-ignored):

```properties
storeFile=/absolute/path/to/swcirc-release.jks
storePassword=...
keyAlias=swcirc
keyPassword=...
```

and make sure the `release` signing config in
`app/src-tauri/gen/android/app/build.gradle.kts` references it (the Tauri CLI
adds this when signing is configured interactively during `tauri android init`;
the checked-in generated project has no signing config so that it stays
portable and secret-free). Re-running `tauri android init` regenerates that
file, so keep the signing configuration in local scripts or environment
variables as well.

---

## 6. iOS application

### 6.1 Prerequisites

- macOS with a full Xcode installation (`xcodebuild -version` must work)
- an installed iOS Simulator runtime for `--target aarch64-sim`
  (Xcode → Settings → Components; without it Tauri reports
  "Xcode Simulator SDK ... is not installed")
- CocoaPods (`brew install cocoapods`, `gem install cocoapods`, or the
  `cocoapods` gem in a bundler-visible path)
- `xcodegen` (used when regenerating the project; the committed project works
  without it)
- Rust targets: `aarch64-apple-ios`, `aarch64-apple-ios-sim`,
  `x86_64-apple-ios` (the `tauri ios init` command installs them)
- An Apple Developer account for device builds: a Development/Distribution
  certificate and a provisioning profile for `dev.swcirc.app`

### 6.2 Build

```sh
./scripts/build-ios.sh                            # release build for devices
./scripts/build-ios.sh --debug                    # debug build for devices
./scripts/build-ios.sh --target aarch64-sim       # simulator build (no signing)
./scripts/build-ios.sh --target aarch64-sim --debug
```

Direct invocation:

```sh
cd app
npx --yes @tauri-apps/cli@2 ios init --ci          # regenerate gen/apple
npx --yes @tauri-apps/cli@2 ios build              # device, release
npx --yes @tauri-apps/cli@2 ios build --debug --target aarch64-sim
npx --yes @tauri-apps/cli@2 ios build --export-method debugging
```

To run on a simulator:

```sh
xcrun simctl boot "iPhone 16"       # or any installed simulator
npx --yes @tauri-apps/cli@2 ios run --target aarch64-sim
```

### 6.3 Signing

- **Simulator builds** need no signing material at all; use
  `--target aarch64-sim` (or `x86_64` on Intel hosts).
- **Device builds** need a team and provisioning profile. In Xcode open
  `app/src-tauri/gen/apple/swcirc.xcodeproj`, select the `swcirc_iOS` target →
  Signing & Capabilities, choose your team and let Xcode manage the profile.
  Tauri also accepts the standard Apple environment variables
  (`APPLE_DEVELOPMENT_TEAM`, `APPLE_SIGNING_IDENTITY`, `APPLE_CERTIFICATE`,
  `APPLE_CERTIFICATE_PASSWORD`, `IOS_MOBILE_PROVISION`, ...).
- **`.ipa` export** requires an App Store Connect or ad-hoc distribution
  profile: `npx tauri ios build --export-method app-store-connect` (or
  `release-testing`). CI cannot produce a signed IPA without Apple secrets; the
  workflow builds an unsigned simulator app instead.

CocoaPods writes `Podfile.lock` and `Pods/` under `gen/apple/`; both are
git-ignored, as are Xcode user data directories.

---

## 7. HarmonyOS NEXT application

The HarmonyOS application is a DevEco Studio project in `app/harmony` that
wraps the web application in an ArkWeb `Web` component:

- bundle name `dev.swcirc.app`, entry module `entry`
- `entry/src/main/ets/pages/Index.ets` loads `$rawfile('web/index.html')`
  with JavaScript enabled and local file access
- `entry/src/main/resources/rawfile/web/` is **generated** and git-ignored; a
  `.gitkeep` placeholder keeps the directory in the repository. The build
  script fills it with the standalone (inline engine) web build, because an
  ArkWeb rawfile page cannot reliably fetch a separate `.wasm` resource
- the app does not request network permissions

### 7.1 Prerequisites

- DevEco Studio 6.x with the HarmonyOS SDK installed. The project declares
  `compatibleSdkVersion` / `targetSdkVersion` `6.0.0(20)` (API 20) and was
  verified with the HarmonyOS 6.1.1 SDK (API 24) that DevEco Studio 6.1 ships;
  hvigor picks the installed SDK and checks API compatibility.
- The DevEco bundled toolchain: `hvigorw`, `ohpm` and its Node.js runtime
  (under `$DEVECO_HOME/tools/`)
- A Huawei developer signing profile for installing on a device (debug signing
  can be generated by DevEco Studio after signing in with a Huawei developer
  account)

The build script auto-detects DevEco Studio on macOS
(`/Applications/DevEco-Studio.app/Contents`) and accepts:

```sh
export DEVECO_HOME=/Applications/DevEco-Studio.app/Contents
export DEVECO_SDK_HOME="$DEVECO_HOME/sdk"
```

### 7.2 Build

```sh
./scripts/build-harmony.sh
```

It builds both web variants, copies them into
`app/harmony/entry/src/main/resources/rawfile/web/` and runs:

```sh
cd app/harmony
hvigorw assembleHap --mode module -p product=default -p buildMode=debug
```

with the DevEco Node.js, `ohpm` and `hvigor` on `PATH`. A HAP is produced at
`app/harmony/entry/build/default/outputs/default/entry-default-unsigned.hap`
when no signing profile is configured (the build succeeds, and hvigor warns
`Will skip sign 'hos_hap'`). A signed HAP
(`entry-default-signed.hap`) and installation on a device require signing.

### 7.3 Signing

1. Open `app/harmony` in DevEco Studio.
2. Sign in with your Huawei developer account when prompted.
3. *File → Project Structure → Signing Configs* → “Automatically generate
   signature” (or supply your own `.p12` keystore, `.cer` certificate and
   `.p7b` profile).
4. Build with DevEco (Run/Build Hap) or rerun `./scripts/build-harmony.sh`.

The signing configuration is written to `app/harmony/build-profile.json5` by
DevEco. Because that file is part of the committed project, keep the
`signingConfigs` array empty in commits and never commit `.p12`, `.cer`,
`.p7b` or keystore passwords — they are git-ignored. A build without signing
produces an unsigned HAP that installs on a device only after signing with
`hvigor`/DevEco and the matching profile.

Building from DevEco Studio directly: *Build → Build Hap(s)/APP(s) → Build
Hap(s)* (debug) or use the terminal command above.

---

## 8. Packaging notes

- **Static CLI builds**: musl targets produce fully static binaries; prefer
  them for distribution (`cargo zigbuild ... --target x86_64-unknown-linux-musl`).
  glibc builds only run on hosts with a glibc at least as new as the build
  host's.
- **Cross toolchains**: `cargo-zigbuild` covers musl and older glibc without a
  full cross environment; `cross` provides ready-made Docker images for more
  exotic architectures (riscv64, s390x, powerpc64le, ...).
- **WASM size**: the release profile already enables thin LTO, one codegen
  unit, stripping and `-C panic=abort`. For the smallest possible module,
  install [binaryen](https://github.com/WebAssembly/binaryen) and run
  `SWCIRC_WASM_OPT=1 ./scripts/build-wasm.sh` (adds `wasm-opt -Oz`), or run
  `wasm-opt -Oz` manually on `web/public/swcirc.wasm`. Measure with
  `ls -l web/public/swcirc.wasm`; the standalone build adds ~33 % for base64.
- **Reproducibility**: CI pins action versions and uses `Cargo.lock` +
  `web/pnpm-lock.yaml`; platform projects are generated by fixed Tauri CLI
  major versions.
- **Signing material** never belongs in the repository. CI builds are unsigned
  or debug-signed; release signing is a local/self-hosted step with secrets
  from the operator's secret store.
- **`dist/`** is a local convenience directory created by the packaging
  scripts; it contains copied installers and is ignored through a generated
  `dist/.gitignore` (the root `.gitignore` is not modified).

---

## 9. Continuous integration and releases

`.github/workflows/ci.yml` runs:

| Job | What it verifies |
| --- | --- |
| `rust` | `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test --workspace` on Ubuntu, macOS and Windows |
| `wasm` | `wasm32-unknown-unknown` build, `web/public/swcirc.wasm` uploaded as an artifact |
| `web` | pnpm install, typecheck and production build of `web/`, `web/dist` uploaded |
| `cross` | `cargo check` for a representative target matrix (Tier 2 Linux, BSD, illumos, Android, WASI, optional musl via zigbuild) |
| `desktop` | Tauri bundles on Ubuntu, Windows and macOS using the wasm/web artifacts |
| `android` | debug-signed APK on Ubuntu with the Android SDK/NDK |
| `ios` | unsigned simulator build on macOS |
| `harmony` | not scheduled: requires DevEco Studio and a signing profile; documented for a self-hosted runner |
| `scripts` | `sh -n` syntax check of every build script |

`.github/workflows/release.yml` runs on `v*` tags: it builds and attaches the
CLI archives for the main desktop targets, the Tauri desktop bundles, and the
wasm/web artifacts. Unsigned builds need no secrets; signing steps are added by
setting the platform-specific secrets described above.

---

## 10. Known limitations and extending the matrix

Known limitations:

- **Synthesis size**: exact transistor minimisation is supported for designs
  that depend on at most four input/state variables; designs with 5-20
  variables use a structural BDD/multiplexer fallback (verified but not
  minimal). See [input-language.md](input-language.md#6-limits).
- **No server component by design**: there is no HTTP API, database or user
  account. Anything that needs a server (shared projects, accounts) is out of
  scope and would be a separate service around the CLI.
- **Mobile/desktop installers are unsigned** unless you supply signing
  material; see the per-platform sections above.
- **App-store packaging**: Tauri produces the bundles, but store submission
  metadata (App Store / Play Store / AppGallery listings), notarisation and
  signing profiles are operator responsibilities.
- **HarmonyOS** requires DevEco Studio and a Huawei developer account for
  signing; the GitHub-hosted CI cannot build a signed HAP.
- **Tier 3 Rust platforms** need a native toolchain or a custom target
  specification; rustup does not install their standard library.
- **WebView requirements**: WebAssembly and ES2020 modules are mandatory. The
  front end shows a clear error instead of failing silently when the engine
  cannot be loaded.
- **No updater/auto-update**: the Tauri shells register only the core
  capability; updates are installed by replacing the package.

To extend the support matrix:

1. **Another native target**: add `rustup target add <triple>` to the build
   recipe, build `swcirc-cli` and add the triple to the `cross` matrix (and,
   for official releases, to the CLI build matrix in `release.yml`).
2. **Another bundle format/platform**: add the bundle type to
   `bundle.targets` in `app/src-tauri/tauri.conf.json` and the matching runner
   and dependencies to the `desktop` job.
3. **Another mobile platform** (for example a community-maintained Tauri
   target): run `tauri <platform> init`, commit the generated project and add
   a build script plus CI job following the Android/iOS pattern.
4. **Another embedded/browser front end**: consume `crates/swcirc-wasm` through
   the ABI in [wasm-abi.md](wasm-abi.md), or `swcirc-core` as a Rust library;
   the netlist contract is in [netlist-format.md](netlist-format.md).
