# HS80 Battery Tray

Shows the battery level of a Corsair HS80 RGB Wireless (dongle `1B1C:0A6B`) in the Windows tray, without iCUE.
Written in Rust (Win32 API via `windows-sys`, no .NET).

## Files
- `hs80-tray\src\main.rs` — the whole app. Sections: HID/Bragi (`find_path`, `transact`, `get_prop`, `read_battery`), tray icon drawing (`make_icon`), tray app (`update`, `show_menu`, `wndproc`, `main`), `--check` console mode (`check`). Settings: `LOW_PERCENT`, `INTERVAL_MS` at the top.
- `hs80-tray\Cargo.toml` — crate + windows-sys features; release profile is size-optimized.
- `build.ps1` — builds with the portable Rust in `..\_tools\rust` (GNU toolchain) or, if missing, cargo from PATH, cache in `%TEMP%\hs80-tray-target`, copies the exe here, then embeds `headphones.ico` + version info with `UpdateResource` (the GNU toolchain has no windres). Stops and restarts a running tray.
- `HS80BatteryTray.exe` — the built app. `HS80BatteryTray.exe --check` prints the reading to the console.
- `headphones.ico` / `make-icon.ps1` — app icon (16–256 px PNG entries) and the script that draws it.
- `install-autostart.ps1` — `Startup\HS80 Battery Tray.lnk` -> the exe, starts it; `-Uninstall` removes the shortcut.

- `README.md` / `README.uk.md`, `LICENSE` (MIT), `docs\icon.png` — for GitHub: https://github.com/BaeronGreg/hs80-battery-tray (public). The exe is not committed; it goes to Releases.

## Protocol (Corsair "Bragi")
- Interface: MI_03 COL04, usage page 0xFF42 / usage 0x01, 64-byte reports.
- Request: `02 09 02 <prop>` (report id 2, target headset via dongle, GET). Prop `0x0F` battery, `0x10` charge state.
- Reply: `01 src cmd status lo hi ...`; status 0 = OK; battery = (lo | hi<<8) / 10 %. Charge: 1 charging, 2 discharging, 3 full.
- No reply / timeout = headset off.
- Raw battery comes in whole percents (always a multiple of 10 tenths) and never reaches 1000; the tray shows 100 % at raw 990 or more (`FULL_TENTHS`, `shown_percent`) or when charge state is 3 (full; never seen live yet). `--check` prints raw value and state.
- Input reports go to every open handle: two readers at once can steal each other's replies -> reads are retried.

## Pitfalls
- Claude Desktop is an MSIX app: new folders it creates under `AppData` are redirected to `AppData\Local\Packages\Claude_*\LocalCache` and are invisible to Windows at logon. Never install under AppData. Run file-writing commands for this project outside the sandbox.
- The tray window is a hidden top-level window (not HWND_MESSAGE) so it gets `TaskbarCreated` and re-adds the icon after Explorer restarts.
- Single instance via mutex `Local\HS80BatteryTray`.
- Task Manager "Publisher" stays empty: the exe is unsigned. CompanyName in version info is set and visible in Explorer, but Task Manager doesn't use it for this column (as observed).
- Xbox controller support was tried and removed at user request (its BLE battery value is coarse with NiMH AAs).

## Changelog
- 2026-11-14: PowerShell script + PowerShell tray app, autostart via VBS.
- 2026-11-15: autostart via `conhost --headless`; moved install out of AppData (MSIX redirect).
- 2026-11-27: C# `HS80BatteryTray.exe` for a clear process name; files moved to this folder.
- 2026-11-27: rewritten in Rust; headphones app icon + version info embedded; `--check` replaces `hs80-battery.ps1`; C# files sent to Recycle Bin.
- 2026-11-27: show 100 % when the headset reports "fully charged" (raw tops out at 99 %); `--check` shows raw value/state.
- 2026-12-19: published on GitHub; `build.ps1` falls back to cargo from PATH.
- 2026-12-22 (v2.0.1): raw 99 % is shown as 100 %, also after unplugging; unit test for it (`cargo test`).
