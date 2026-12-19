<div align="center">

<img src="docs/icon.png" width="112" alt="Іконка з навушниками">

# HS80 Battery Tray

**Рівень заряду навушників Corsair HS80 RGB Wireless у треї Windows, без iCUE.**

### [⬇ Завантажити HS80BatteryTray.exe](https://github.com/BaeronGreg/hs80-battery-tray/releases/latest/download/HS80BatteryTray.exe)

[English](README.md)

</div>

Один невеликий exe, написаний на Rust. Не має залежностей, не потребує прав адміністратора і не звертається до мережі.

## Що показує

Іконка в треї — це число, заряд у відсотках:

| Іконка | Значення |
|---|---|
| зелена | понад 50 % |
| жовта | 21–50 % |
| червона | 20 % або менше; один раз з'являється сповіщення |
| блакитна | заряджаються |
| `--` | навушники вимкнені |
| `?` | радіомодуль не знайдено |

Заряд зчитується раз на хвилину. Клік лівою кнопкою оновлює його одразу, у меню правої кнопки є **Refresh** і **Exit**.

## Підтримувані навушники

Лише **Corsair HS80 RGB Wireless** через USB-радіомодуль (USB ID `1B1C:0A6B`). Програму перевірено тільки на цій моделі. Підключення через Bluetooth чи USB-кабель не підтримується.

## Встановлення

1. Покладіть `HS80BatteryTray.exe` у постійну папку і запустіть.
2. Щоб програма стартувала разом із Windows, покладіть поруч [`install-autostart.ps1`](install-autostart.ps1) і виконайте:

   ```powershell
   powershell -ExecutionPolicy Bypass -File install-autostart.ps1
   ```

   Та сама команда з `-Uninstall` закриває програму і прибирає її з автозавантаження.

Exe не має цифрового підпису, тому Windows SmartScreen може показати попередження. Програму можна зібрати й самостійно.

Вивести заряд у консоль:

```powershell
.\HS80BatteryTray.exe --check
```

## Збирання

Встановіть [Rust](https://rustup.rs) і виконайте:

```powershell
powershell -ExecutionPolicy Bypass -File build.ps1
```

Поріг попередження й інтервал опитування — константи `LOW_PERCENT` та `INTERVAL_MS` у [`main.rs`](hs80-tray/src/main.rs). Протокол описано в [англійському README](README.md#how-it-works).

## Ліцензія

[MIT](LICENSE). Це неофіційний проєкт, не пов'язаний із Corsair. Corsair та iCUE — торговельні марки їхнього власника.
