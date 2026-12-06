# Build and packaging scripts

All POSIX scripts are plain `sh` (they also run under `dash`, `ash` and Git
Bash), resolve the repository root from their own location, check their
prerequisites with actionable messages and print the paths of the files they
produce. Run them from anywhere:

```sh
./scripts/build-wasm.sh
```

| Script | What it does | Output |
| --- | --- | --- |
| `build-wasm.sh` | Builds `crates/swcirc-wasm` for `wasm32-unknown-unknown` with size-oriented flags. | `web/public/swcirc.wasm` |
| `build-web.sh` | Runs `build-wasm.sh`, installs the web dependencies with pnpm and builds the front end. | `web/dist` |
| `build-standalone-web.sh` | Copies `web/dist` and inlines the engine as base64 (`globalThis.__SWCIRC_WASM_BASE64__`), for WebViews that cannot fetch a local `.wasm` file. | `web/dist-standalone` |
| `build-cli.sh` | Native release build of the command line tool. | `target/release/swcirc` |
| `build-desktop.sh` | Builds the web front end, then bundles the Tauri desktop application for the current platform. | `app/src-tauri/target/release/bundle` |
| `build-android.sh` | Detects the Android SDK/NDK/JDK, builds the web front end and a Tauri Android APK. | `app/src-tauri/gen/android/app/build/outputs/apk/...`, copied to `dist/` |
| `build-ios.sh` | Builds the web front end and the Tauri iOS application (device or simulator). | `app/src-tauri/gen/apple/build/...` |
| `build-harmony.sh` | Builds both web variants, copies them into the HarmonyOS rawfile directory and runs the DevEco `hvigorw assembleHap` build. | `app/harmony/entry/build/...`, copied to `dist/` when a HAP is produced |
| `build.ps1` | PowerShell 7 equivalent for Windows: `-Target cli|wasm|web|desktop`. | same as the matching POSIX script |
| `check-i18n.mjs` | Validates the web translation files (maintained with the front end). | exit status |

Platform prerequisites, signing instructions and the supported target matrix
are documented in [docs/platforms.md](../docs/platforms.md).

## Environment

The scripts honour the usual cargo variables (`CARGO_TARGET_DIR`, `RUSTFLAGS`)
and the platform variables for the mobile builds (`ANDROID_HOME`, `NDK_HOME`,
`JAVA_HOME`, `DEVECO_HOME`, `NODE_HOME`); everything has a sensible default and
can be overridden per invocation:

```sh
ANDROID_HOME="$HOME/Android/Sdk" NDK_HOME="$HOME/Android/Sdk/ndk/27.0.12077973" \
    ./scripts/build-android.sh --debug
```

`build-wasm.sh` also supports `SWCIRC_WASM_OPT=1` to run `wasm-opt -Oz` when
[wasm-opt](https://github.com/WebAssembly/binaryen) is installed.

The `dist/` directory is created on demand and ignored by a generated
`dist/.gitignore`; no build product is meant to be committed.
