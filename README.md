# SWOS United Career Editor v0.3

**Author:** Karim Norman Gorjux (karim@gorjux.net)

A native Rust desktop editor for **offline** SWOS United career saves (JSON schema 3). Built with egui/eframe. No Python or jq is required. This is an independent project, not affiliated with SWOS United.

## macOS

Unzip the macOS archive, then open the application. This is an ad-hoc signed local test build, not notarized. macOS may require approval in Privacy & Security. Select a .CAR file, choose changes, close SWOS United, and apply. Every write creates a uniquely named backup in a separate backup folder. For the game’s save directory, the editor creates a sibling `backups/` directory outside `save/`; for other locations, it creates a `backups/` subdirectory. Copy a backup to its original save filename while the game is closed to restore it.

The tested save folder is `~/Library/Application Support/SWOSU/save`; older builds may use `~/Library/Application Support/SWOS/save`. The application detects both on macOS.

## Features

- Club balance: 0–100 million, adjusting old balance by the same delta.
- View the entire valid career squad with position, base market value, availability and first-team/reserve status. Select a row to edit that player.
- Recover injuries and reset availability status globally or for one player; clear card counts independently. Recovery resets both `injury` and `status_bucket`, so it may also clear a suspension. Does not change undocumented global availability caches.
- Set season transfer quota (experimental, 0–100; in-game limits may be lower).
- Disable the current FFP flag and clear the current transfer block; subsequent game logic may re-enable it.
- Edit an outfield player’s seven numeric skills (0–15) and select a market value in euros from the 50 discrete historical SWOS price tiers. Code 49 is the top €15M+ tier (may display as €15M in-game). The displayed game value can vary with form. For goalkeepers, only the price is editable; the outfield skills remain unchanged. Old SWOS releases had goalkeeper animation issues above €4.5M; this limitation has not been confirmed in United.
- Inspect current club, squad, balance, quota and FFP status.
- Restore functionality via automatic timestamped backups. No global CPU/player modifications.
- Keep all unchanged JSON bytes untouched. Match same-club mirror players by unique name. Do not rewrite global availability flags or competition results.
- Detect source changes on disk before replacing it; reject unsupported schemas, invalid JSON and duplicate keys.

These patches are verified at the JSON level; the game can recompute or clamp offsets, injuries, cards, prices and transfer quotas. No guarantee that every patch persists after another game week. Test a disposable career copy before using the original.

## Build

Rust stable (tested with Rust 1.92, macOS ARM64):

```sh
cargo build --release --locked
cargo run --locked -- /path/to/CAREER.CAR
cargo run --locked -- --inspect /path/to/CAREER.CAR
cargo test --locked
bash scripts/bundle-macos.sh
```

Run integration test on a copy of an actual save:

```sh
SWOS_TEST_SAVE="/path/to/CAREER.CAR" cargo test --locked -- --nocapture
```

The test reads the supplied save and works solely on a temporary copy. It never edits the supplied file.

## Design

- `src/json.rs`: bounded recursive JSON parser with source byte spans; validated before writing. Used instead of an unavailable serde_json dependency in this build environment.
- `src/save.rs`: validated save model, patching, backups and tests.
- `src/main.rs`: eframe UI and read-only inspection command.

Windows uses a PowerShell OpenFileDialog; Linux uses zenity or kdialog if installed. Manual path entry works on all platforms. Windows and Linux builds are configured for native runners. The editor has no network access or save-management server.

## Version 0.2 validation

Automated tests cover the price table, backups outside the save folder, targeted recovery, keeper price-only edits, and other cheats. Tested using a temporary copy of a real career save containing an unavailable player (injury=0, status_bucket=7). Both values become zero after recovery. In-game confirmation of that status reset is still required.

Price tiers: https://paul.swos.eu/sensi/editing.htm

Goalkeeper reference: https://sensiblesoccer.de/forum/pc/23804-goalkeeper-value and https://sensiblesoccer.de/forum/bug-and-feature-reports/26827-goalkeeper-teleporting-bug (older versions).

## Building version 0.3 on each platform

### Linux x86_64 (Fedora / Ubuntu)

Install Rust and native OpenGL/X11/Wayland build libraries. On Ubuntu:

```sh
sudo apt install libx11-dev libxi-dev libxcursor-dev libxrandr-dev libxinerama-dev libxkbcommon-dev libwayland-dev libgl1-mesa-dev pkg-config
cargo test --locked
cargo build --release --locked
./target/release/swos-career-editor
```

On Fedora use the equivalent `libX11-devel libXi-devel libXcursor-devel libXrandr-devel libXinerama-devel libxkbcommon-devel wayland-devel mesa-libGL-devel pkgconf-pkg-config` packages. The executable requires a working desktop graphics stack. Native file selection uses zenity or kdialog when available.

### Windows x86_64

Install Rust using the MSVC toolchain and the Visual Studio C++ Build Tools. In PowerShell:

```powershell
cargo test --locked
cargo build --release --locked
.\target\release\swos-career-editor.exe
```

### GitHub Actions

The included `.github/workflows/build.yml` builds and tests on native macOS, Linux and Windows runners. Push a version tag or run the workflow manually to obtain platform-specific archives.

## Releases and license

All pushes to main and pull requests build and run tests. Pushing a version tag
matching Cargo.toml (for example `v0.3.0`) builds Linux x86_64, Windows x86_64,
macOS Apple Silicon and macOS Intel in parallel. Once all four jobs succeed,
the publish job attaches the archives and SHA256 checksums to a GitHub Release.
GitHub-hosted macOS builds are ad-hoc signed, not notarized. The manual workflow also supports publishing the current version from main by enabling its publish input.

```sh
git tag -a v0.3.0 -m "SWOS United Career Editor v0.3.0"
git push origin v0.3.0
```

Released under the MIT license. See LICENSE.
