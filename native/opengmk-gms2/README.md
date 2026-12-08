# ZERO — OpenGMK Vulkan experiment (milestone 0)

This separate branch targets GameMaker Studio bytecode 17, using Reloaded-OpenGMK as the selected future engine base, not gmrunner or libyoyo. No game assets are included in this module.

Pinned upstream: https://github.com/Klisee/Reloaded-OpenGMK/tree/c172c32f5cc9f6165a6619683b0ee2875168174a
The upstream Android engine contains the `backend-wgpu` feature and renderer under `engine/src/OpenGMK/gm8emulator/src/render/wgpu_backend`. It currently targets GameMaker 8, not Studio. Upstream is GPL-2.0-only; use wgpu under its MIT option and preserve notices and source obligations when distributing.

## Implemented now
A standalone dependency-free Rust reader for FORM chunk boundaries, GEN8 bytecode version, and resource pointer-table counts. It does not execute GML, decode assets, generate ARM64 code, or initialize Vulkan. Strict FORM size validation may need adjustment against genuine inputs. No changes to the published APK.

```sh
cargo test --manifest-path native/opengmk-gms2/Cargo.toml
cargo run --manifest-path native/opengmk-gms2/Cargo.toml -- /path/to/legit/data.win
```

Format reference: UndertaleModTool's public format documentation and GEN8 model (behavior only, independent Rust implementation):
https://github.com/UnderminersTeam/UndertaleModTool/blob/master/UndertaleModLib/Models/UndertaleGeneralInfo.cs

## Next acceptance gates
1. Validate real locally imported game data; map CODE, VARI, FUNC, STRG, ROOM, OBJT, SHDR and TXTR resource structures.
2. Add Studio resource adapters to the pinned OpenGMK engine and a typed bytecode decoder/IR with synthetic tests. Fail explicitly on unsupported instructions.
3. Implement AOT ARM64 generation for verified subsets; dynamic GML values, methods, structs, events and built-ins still require runtime helpers.
4. Connect renderer to the actual game resource model. Vulkan-only experimental mode must log the selected physical adapter and backend and fail rather than silently use GLES.
5. Draw verified synthetic scene on physical Android hardware, then run imported game initialization and compare output with the existing reference. No claim of playability or speed until tested.

## Local-only original startup diagnostic

Public CI builds the independent compiler and runs synthetic tests on standard hosted runners. Do not enter a game-file share URL into a public workflow, and do not commit generated game code or original resources. Run the integration locally on Linux x86-64 (or WSL), using Clang and Cargo, with your own matching copy of data.win:

```sh
bash native/opengmk-gms2/tools/run-local-startup.sh /path/to/data.win ordered
```

Alternatively, extract the matching public CI compiler artifact into a separate directory and set `ZERO_COMPILER_BUNDLE=/path/to/extracted-artifact` before running the command. Cargo is then unnecessary. Use `room-only` as the second argument for the older diagnostic. The script verifies the original hash, compiles locally, creates isolated saves and logs in a private temporary directory, and propagates failure status. There are no game-data network requests or artifact uploads. This is a Linux logical startup diagnostic, not an Android APK.
