# SWOS United Career Editor

I created this editor after taking Cerignola all the way to Serie A. Some players kept losing value even when they didn't deserve it. I also wanted to have a bit of fun with my career.

Written in Rust and vibe-coded. No Python or installation of extra tools required.

## Download

[Latest release](https://github.com/karimone/swos-united-career-editor/releases/latest)

Available for Windows, Linux and macOS (Intel and Apple Silicon).

## What can you do?

* Change the club budget up to €100M.
* Edit player skills, market values and shirt numbers.
* Recover injured players, reset availability, form and cards.
* Boost individual players or the entire squad, including using other teams as a reference.
* Compare and restore original player values and skills from the official SWOS United 2026/27 database, downloaded and cached automatically.
* Recalculate wages and running costs, and set a weekly spending limit.
* View the whole squad, including nationality, position, goals, wages and player ratings.

Goalkeeper ability is linked to price. The editor limits new goalkeeper prices to €4.5M to avoid potential game issues.

## How to use it

1. Close SWOS United.
2. Open your `.CAR` career save with the editor.
3. Make your changes and click **Apply selected changes**.

A backup is created before every save modification, outside the game's save directory. Your career data stays on your computer.

## Compatibility

Tested only with SWOS United 1.0 (including 1.0c) on macOS Apple Silicon. Other game versions and in-game behaviour on Windows and Linux have not been verified. Some changes may be recalculated by the game. The wage repair uses standard career rules, not custom mods.

The macOS app is not notarized, so macOS may require approval in Privacy & Security.

## Build from source

```sh
cargo build --release --locked
cargo test --locked
```

[Technical notes and platform build instructions](docs/technical-notes.md)

**Author:** Karim Norman Gorjux (karim@gorjux.net)

MIT license. Independent project, not affiliated with SWOS United.
