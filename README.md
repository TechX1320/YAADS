# YAADS 2 · Android device toolkit

Run a read-only health check, compare battery drain and launcher smoothness, and test one reversible change at a time. YAADS uses USB ADB and the capabilities reported by the connected device. Phones, foldables and tablets use the same code. No ROM, chipset, GApps or root manager is assumed for normal use.

**Developer preview · 2.0.0-alpha.4**. Test on a spare device first. The Windows x64 build is unsigned. Root tuning is experimental. No battery improvement is guaranteed.

## Getting started

With the portable Windows package, extract the ZIP, turn on USB debugging and authorize the computer. Open **Start-YAADS.cmd**. If you need ADB, use **Setup-ADB.cmd** or install [Google Platform-Tools](https://developer.android.com/tools/releases/platform-tools). For a shared or supervised tablet, open **Family-Scan.cmd** for one read-only report without package names.

This branch contains source. To run from a checkout, install [stable Rust](https://rustup.rs/) and Platform-Tools, then run the following in the repository folder.

~~~sh
cargo run --locked -- no-root
~~~

For Windows packaging run `cargo build --release --locked` on Windows and put `target\release\yaads.exe` alongside the launchers in `windows`. See [the field guide](docs/FIELD-GUIDE.md) for setup, risk levels, root support, the screen-off experiment and recovery. See [the research notes](docs/RESEARCH.md) for sources, limitations and the test plan.

| Menu | Direct command | What to expect |
| --- | --- | --- |
| C | `yaads check` | Shareable compatibility report with no serial, model, package names or raw logs |
| 1 | `yaads scan` | Text and offline HTML reports, measured conditions, possible changes and tradeoffs |
| 2 | `yaads family` | Scan only, no package inventory or app names |
| 3 / 4 | `yaads start` / `yaads finish` | Compare unplugged intervals without resetting Android counters |
| 5 | `yaads frames` | Compare launcher frame counters over a repeated swipe test |
| 6 | `yaads tune` | One supported setting with an undo record and readback |
| 7 | `yaads apps` | Review explicitly listed optional preloads, one at a time |
| 8 | `yaads restore` | Review per-device backups and reverse verified changes |
| I | `yaads root-info` | Read-only root and CPU inspection, including when ownership is inconclusive |
| R | `yaads root` | Optional CPU trial or local Magisk ZIP including a screen-off mode |

The no-root menu excludes R and I. On a userdebug build that already supports rooted debugging, use `adb root` and then the full menu for root tests. Run `adb unroot` afterward. Android 16 builds may successfully return an empty owner list. YAADS checks both commands and corroborates an empty result against the full device-policy dump, a single owner user, completed setup and the absence of device admins. Android 16 devices with a preinstalled Google supervision component must also report the complete inactive supervision state for user 0. Unknown, supervised or managed states remain read-only. Explicit firmware refusals of package disabling are recorded per device/build only after verified unchanged state; the tool skips those packages instead of attempting alternative removal methods. Reconnect the original device to finish an interval. On Windows, open **Open-Reports.cmd** or `%LOCALAPPDATA%\YAADS\Studio`. On Linux the working directory contains `YAADS-data`. Keep these folders private. No reports are uploaded. The settings and app paths target Android 8+ where owner checks and readback work. Unsupported readings stay unavailable.

### Existing users

The [classic YAADS toolkit](CLASSIC.md), its `Start.cmd`, pinned `start.ps1` and existing backups are unchanged. The classic one-liner still starts that version. Use its own Restore command for classic backups. Changes in this branch do not update the stable launcher.

### Validation

~~~sh
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
cargo build --locked
python3 tests/integration.py
node tests/smoke.cjs
~~~

Integration tests use Linux, Python 3 and a simulated ADB executable, including a synthetic Android 16 policy dump matching the layout observed on real iodéOS hardware. BusyBox ash is preferred for screen-module tests, with Bash as a fallback. They run without a phone. Never point test fixtures at a physical device.
