# Technical notes

**Author:** Karim Norman Gorjux (karim@gorjux.net)

A native Rust desktop editor for **offline** SWOS United career saves (JSON schema 3). Built with egui/eframe. No Python or jq is required. This is an independent project, not affiliated with SWOS United.

[Download the latest release (Windows, Linux and macOS)](https://github.com/karimone/swos-united-career-editor/releases/latest)

## Compatibility

Tested only with **SWOS United 1.0**, the latest version at the time of release (macOS ARM64 game build dated 2026-12-22, build `0BAAF44F`). Compatibility with older versions, other SWOS editions, and future game updates has not been verified. The editor builds for Windows, Linux and macOS; in-game testing has been performed on macOS ARM64 only.

## macOS

Unzip the macOS archive, then open the application. This is an ad-hoc signed local test build, not notarized. macOS may require approval in Privacy & Security. Select a .CAR file, choose changes, close SWOS United, and apply. Every write creates a uniquely named backup in a separate backup folder. For the game’s save directory, the editor creates a sibling `backups/` directory outside `save/`; for other locations, it creates a `backups/` subdirectory. Copy a backup to its original save filename while the game is closed to restore it.

The tested save folder is `~/Library/Application Support/SWOSU/save`; older builds may use `~/Library/Application Support/SWOS/save`. The application detects both on macOS.

## Features

### Wage synchronization (0.5.2)

The Finances tab shows weekly and seasonal wages and previews **Recalculate all wages on Apply**.
Use it to realign an existing career after restoring or lowering player prices. Price and ordinary
form edits automatically synchronize the affected players when the standard payroll layout is supported.
The editor uses the game's integer wage formula, including form, reserve and trialist discounts, and
updates the cached weekly wages by file slot, total wages, team value and running costs together.
Already-paid expenses, balances and FFP history are left unchanged. FFP's forward wage bill is based on
weekly wages multiplied by the saved wage scaling divisor.

This supports default SWOS United career parameters only. Loan/unknown wage states are preserved;
special squad extras/B-team layouts, inconsistent slot mappings and detectable nonstandard running costs
are not repaired automatically. The UI reports when synchronization cannot be performed. Custom career
mods may use different rates even if their saved values look standard. Check the result in-game on a
disposable copy before editing your main career.

CLI: `swos-career-editor --recalculate-wages FILE.CAR` previews; append `--apply` to save with a backup.


### Original player reference, restore and tabs (0.5.1)

The editor automatically loads the cached [SWOS United 2026/27 database](https://swosunited.com/world26-27/swos-database-2627.xlsx)
on startup. If the cache is missing or invalid, it downloads and validates the official workbook in the background.
Subsequent launches use the local cache without an internet connection. **Refresh database** downloads a fresh copy;
a failed refresh leaves the previous valid copy untouched. Manual import is also available and persists in the same cache.
No copy of the third-party workbook is bundled or redistributed.

Cache locations (outside the game's save directory):

* macOS: `~/Library/Caches/swos-united-career-editor/`
* Linux: `$XDG_CACHE_HOME/swos-united-career-editor/` or `~/.cache/swos-united-career-editor/`
* Windows: `%LOCALAPPDATA%/swos-united-career-editor/cache/`

The `SWOS_EDITOR_CACHE_DIR` environment variable overrides the cache directory. Only the public workbook is
downloaded over HTTPS; career saves and player edits remain local. Run `swos-career-editor --cache-reference`
to load or download the cache without the GUI, or append `--refresh` to refresh it.

The editor compares the active career squad to club records by player name, nationality and role.
National team duplicates, ambiguous matches and unknown players are not automatically selected.
The squad overview and individual editor show the original base price and technical skills.

**Restore original squad** previews exact reference prices and/or outfield skills. Unlike the old maximum
multiplier, the restore operation can raise or lower values and can be used repeatedly or combined with
queued changes. Goalkeeper ability is linked to price; loan, trial and special statuses are skipped.
The Squad tab displays current editable skills and the original skills and price below them. Prices
can be set directly in each row. Team tools, Finances, and Database have separate tabs. Squad recovery is above the player table, with search, filters and a sticky header. Each individual skill has a 0–7 dropdown; the original entry is marked in gold in the dropdown and in the row. Missing original references may indicate a game-generated new player/loan or a database mismatch; they are not automatically restored. The expandable legend explains form, skill abbreviations, stars and statuses.

Command-line read-only comparison: `swos-career-editor --reference FILE.CAR DATABASE.xlsx`.
Only the 2026/27 workbook layout and the latest SWOS United 1.0 career schema have been tested.


### Finance protection (0.4.3)

- Shows the saved weekly payroll, running costs and total, plus a conservative full-rate projection from proposed prices/form. Each player shows the saved weekly wage. The projection uses the default United wage and upkeep calculations, does not assume academy discounts, and is not a guarantee of the actual next season bill.
- An optional maximum weekly cost limits new price increases; individual and team boosts may improve skills without increasing prices. A team boost uses roster order when allocating the remaining price budget. Manual changes that raise projected costs above the selected budget are rejected.
- Guards the known SWOS United 1.0c panic 0x9232, a 16-bit overflow in match gate calculations. If required, Apply raises the saved gate divisor (with headroom) using saved total team value and, for financial edits, the projected value. The change is visible before saving and receives the usual backup. It does not alter wages or artificially lower team values. The Saluzzo 43 → 56 repair was confirmed in-game by the user. SWOS may reset the divisor when changing seasons; recheck at that point. Custom career parameter mods may use different formulas.
- The original save is backed up before replacement. Contract, trial, reserve and loan markers are not reset as normal form. Player-value dirty flags are set where present after player edits, without rewriting the undocumented global caches.
- Ratings and displayed market-value estimates were cross-checked against [SWOS Forge 1.0.2](https://github.com/Ghizza/swos-forge/blob/main/SWOSForge-v1.0.2.py); financial calculations against the official [SWOS United career status implementation](https://github.com/SWOS-United/SWOS-United/blob/main/src/career_status.c). The independent Rust editor implements the observed data rules; no game assets are bundled.



- **Team Boost:** choose official database records for opponents belonging to a division known in the career save, an individual database club, career opponents, or relative growth. The workbook labels countries rather than domestic divisions, so division membership comes from the career save; if no division peers are available choose a reference club. Role-level 25th/50th/75th percentile targets support Modest, Balanced and Strong upgrades, including zero-skill players. Outfield prices remain unchanged by default; enable benchmark-based price growth separately. Goalkeepers are price-based and financial limits apply. Preview, queue, and combine with original restores or player edits before saving.

- Club balance: 0–100 million, adjusting old balance by the same delta.
- View the whole squad in a wide table with nationality, position, ability and market-value stars, base value, goals, raw form, availability, and first-team/reserve status. Select a player to open the individual editor. The goal column sums the first two saved counters (league and cup, inferred from the classic data format); remaining counters are visible in the tooltip. Nationalities are based on the legacy codes cross-checked against the installed United national squads; ambiguous or unknown codes are displayed without guessing.
- **Individual Boost:** use the separate Boost + / − controls to raise or lower outfield ability half-levels without changing price. Goalkeeper boosts move one price tier because their ability depends on price, and new prices are capped at €4.5M. Prices are editable directly via the drop-down and separate + / − buttons. Effective outfield skills remain 0–7, preserving raw high bits; original database values and ratings are visible in the squad and individual editor.
- Change shirt numbers (1–99) for first-team and reserve players. Duplicate numbers are highlighted; new collisions are rejected at save time. Existing duplicates remain untouched unless edited.
- Step the price up or down with + and − next to the dropdown. Existing above-cap values are retained until explicitly edited.
- Reset player form to zero individually or for the whole squad. Only the saved per-player form field and matching same-club copies are updated; the undocumented global form modifier array and cached match value are left untouched. Form and availability have separate undoable reset buttons in the squad table. In-game effects require confirmation.
- Recover injuries and reset availability status globally or for one player; clear card counts independently. Recovery resets both `injury` and `status_bucket`, so it may also clear a suspension. Does not change undocumented global availability caches.
- Set season transfer quota (experimental, 0–100; in-game limits may be lower).
- Disable the current FFP flag and clear the current transfer block; subsequent game logic may re-enable it.
- Edit an outfield player’s seven effective numeric skills (0–7) directly in the squad row or player editor (raw codes 0–15 preserve their high bit) and select a market value in euros from the 50 discrete historical SWOS price tiers. Code 49 is readable as €15M+ (may display as €15M in-game); new prices are capped at code 48, or 40 for goalkeepers. The displayed game value can vary with form. For goalkeepers, only the price is editable; the outfield skills remain unchanged. Old SWOS releases had goalkeeper animation issues above €4.5M; this limitation has not been confirmed in United.
- Inspect current club, squad, balance, quota and FFP status.
- Restore functionality via automatic timestamped backups. No global CPU/player modifications.
- Respect the saved active career squad count (`career_num_players`), ignoring stale named reserve slots beyond it. The editor does not erase those records.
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

Windows uses a PowerShell OpenFileDialog; Linux uses zenity or kdialog if installed. Manual path entry works on all platforms. Windows and Linux builds are configured for native runners. The editor has no save-management server; network access is limited to the optional official reference download.

## Version 0.2 validation

Automated tests cover the price table, backups outside the save folder, targeted recovery, keeper price-only edits, and other cheats. Tested using a temporary copy of a real career save containing an unavailable player (injury=0, status_bucket=7). Both values become zero after recovery. In-game confirmation of that status reset is still required.

Price tiers: https://paul.swos.eu/sensi/editing.htm

Goalkeeper reference: https://sensiblesoccer.de/forum/pc/23804-goalkeeper-value and https://sensiblesoccer.de/forum/bug-and-feature-reports/26827-goalkeeper-teleporting-bug (older versions).

## Building on each platform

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
matching Cargo.toml (for example `v0.5.2`) builds Linux x86_64, Windows x86_64,
macOS Apple Silicon and macOS Intel in parallel. Once all four jobs succeed,
the publish job attaches the archives and SHA256 checksums to a GitHub Release.
Version-specific release notes can be written to `.github/release-notes/vX.Y.Z.md`. Publishing uses these notes when present; updating the notes for the current version on main also updates the published description without replacing its downloads.

GitHub-hosted macOS builds are ad-hoc signed, not notarized. The manual workflow also supports publishing the current version from main by enabling its publish input.

```sh
git tag -a vX.Y.Z -m "SWOS United Career Editor vX.Y.Z"
git push origin vX.Y.Z
```

Released under the MIT license. See [LICENSE](../LICENSE).
