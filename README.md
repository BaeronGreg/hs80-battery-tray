<div align="center">

<img src="docs/icon.png" width="112" alt="Headphones icon">

# HS80 Battery Tray

**Battery level of the Corsair HS80 RGB Wireless headset in the Windows tray, without iCUE.**

[![Release](https://img.shields.io/github/v/release/BaeronGreg/hs80-battery-tray?label=release&color=22c55e)](https://github.com/BaeronGreg/hs80-battery-tray/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-2ea44f)](LICENSE)

### [⬇ Download HS80BatteryTray.exe](https://github.com/BaeronGreg/hs80-battery-tray/releases/latest/download/HS80BatteryTray.exe)

[Українська](README.uk.md)

</div>

A single small exe written in Rust. It has no dependencies, needs no administrator rights and makes no network connections.

## What it shows

The tray icon is a number, the charge in percent:

| Icon | Meaning |
|---|---|
| green | more than 50 % |
| yellow | 21–50 % |
| red | 20 % or less; a notification appears once |
| blue | charging |
| `--` | the headset is off |
| `?` | the USB dongle was not found |

The level is read once a minute. Left-click the icon to refresh it now; right-click for **Refresh** and **Exit**.

## Supported headset

Only the **Corsair HS80 RGB Wireless** through its USB dongle (USB ID `1B1C:0A6B`). It is the only model this was tested on. Bluetooth and USB cable connections are not supported.

## Install

1. Put `HS80BatteryTray.exe` in a permanent folder and run it.
2. To start it with Windows, put [`install-autostart.ps1`](install-autostart.ps1) next to the exe and run:

   ```powershell
   powershell -ExecutionPolicy Bypass -File install-autostart.ps1
   ```

   The same command with `-Uninstall` closes the app and removes it from startup.

The exe is not code-signed, so Windows SmartScreen may warn about it. You can build it yourself instead.

To print the level in a console:

```powershell
.\HS80BatteryTray.exe --check
```

## Build

Install [Rust](https://rustup.rs), then run:

```powershell
powershell -ExecutionPolicy Bypass -File build.ps1
```

The script builds the exe and adds the icon and version info to it. The warning level and polling interval are the constants `LOW_PERCENT` and `INTERVAL_MS` in [`main.rs`](hs80-tray/src/main.rs).

## How it works

The app sends a 64-byte HID report to the dongle's vendor interface (usage page `0xFF42`, usage `0x01`):

| | Bytes |
|---|---|
| Request | `02 09 02 <property>`: `0F` is the battery level, `10` is the charging state |
| Reply | `01 <source> <command> <status> <low> <high>` |

Status `0` means OK. The level is in tenths of a percent. The charging state is `1` charging, `2` discharging, `3` full.

The request format for related Corsair headsets is known from [HeadsetControl](https://github.com/Sapd/HeadsetControl), which supports many other models.

## License

[MIT](LICENSE). This is an unofficial project, not affiliated with or endorsed by Corsair. Corsair and iCUE are trademarks of their owner.
