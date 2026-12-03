<div align="center">

# fw-ams

**Framework Advanced Monitoring System**

Battery, USB-C Power Delivery, thermals and expansion cards of your Framework laptop at a glance –
with a tray quick view, notifications, battery care and optional CPU tuning.

[![Build](https://github.com/M-0-K/fw-ams/actions/workflows/build.yml/badge.svg)](https://github.com/M-0-K/fw-ams/actions/workflows/build.yml)
[![Release](https://img.shields.io/github/v/release/M-0-K/fw-ams?include_prereleases&label=Release)](https://github.com/M-0-K/fw-ams/releases/latest)
[![License: GPL v3](https://img.shields.io/badge/License-GPLv3-blue.svg)](LICENSE)
![Windows | Linux](https://img.shields.io/badge/Platform-Windows%20%7C%20Linux-lightgrey)

[**Download**](https://github.com/M-0-K/fw-ams/releases/latest) ·
[Features](#features) ·
[Installation](#installation) ·
[Reset](#reset-and-uninstall) ·
[Contributing](CONTRIBUTING.md) ·
[Deutsch](README.md)

</div>

> [!NOTE]
> fw-ams is a community project and not affiliated with Framework Computer Inc.
> "Framework" is a trademark of Framework Computer Inc.

The user interface is available in **English and German**. By default it follows the language of
the operating system (German for German locales, English otherwise); you can pick it under
**Settings → Appearance → Language**.

## Features

### Monitoring (no admin rights, Windows and Linux)

| | |
|---|---|
| **Battery** | State of charge, charge/discharge power, time left or time to the charge limit, health (capacity vs. new), charge cycles, temperature |
| **USB-C Power Delivery** | Per port: charger or device, negotiated voltage, current and power, EPR, DisplayPort Alt Mode, VCONN, data role |
| **Expansion cards** | Which card sits in which slot – as a top view of the laptop, with the slot's capabilities (USB4, display, charging) and hints like "USB-A in the rear raises standby power draw" |
| **Thermals** | All EC temperature sensors, fan speed, throttling (power limit, PROCHOT) |
| **Tray quick view** | Hover over the tray icon: state of charge, power per port and all slots at a glance |
| **Notifications** | Battery low / critical, charge limit reached, weak charger, throttling, high temperature, card plugged/removed |

**Remembering cards:** Passive cards do not always report – a USB-C card is invisible without a
device, a USB-A card often after standby too. fw-ams remembers what was last detected for sure in
which slot and keeps showing it (faded, with "↺").

### Advanced features (optional, Windows)

These features change the system and can be switched off completely under **Settings → Advanced
features**.

- **Battery care:** charge limit (e.g. 80 %) and a gentle charge current through the embedded
  controller, "charge to 100 % once" before a trip
- **Power saver:** below an adjustable battery level, automatically "best power efficiency" and a
  saver profile, then back to the previous mode
- **CPU tuning** (AMD Ryzen AI 300 "Strix/Krackan Point", Ryzen AI Max "Strix Halo"): power limits
  (STAPM, PPT fast/slow), temperature limit, Curve Optimizer, max. clock, boost, EPP – separately
  for AC, battery and power saver
- **Live analysis:** power draw, temperature and clock of the last minutes, which limit is
  holding the CPU back right now, where the power goes

Every value transparently shows **default, set, sent and actual (hardware)** and a status like
"applied", "limited by the firmware" or "overridden and restored".

## Supported devices

| Device | Monitoring | Card detection | CPU tuning |
|---|---|---|---|
| Laptop 13 (AMD Ryzen AI 300) | ✓ | ✓ calibrated | ✓ Windows |
| Laptop 13 (AMD Ryzen 7040) | ✓ | ✓ | – |
| Laptop 13 (Intel 11th–13th gen, Core Ultra) | ✓ | ✓ | – |
| Laptop 16 (AMD 7040, AI 300) | ✓ | ✓ | ✓ AI 300, Windows |
| Laptop 12 | ✓ | ✓ | – |
| Desktop (Ryzen AI Max) | ✓ | – | ✓ Windows |

"Calibrated" means: active cards are mapped to a slot through their USB port. On other models this
is derived from the USB-C port state – help with [calibrating](docs/development.md#slots-kalibrieren)
is welcome! Other devices show the operating system's generic battery values.

## Installation

### Windows 10/11

1. Install the **Framework Driver Bundle** and a current BIOS (contains the EC driver fw-ams reads
   through without admin rights) – [Framework Support](https://knowledgebase.frame.work/).
2. Download and run `fw-ams_<version>_x64-setup.exe` from the
   [releases](https://github.com/M-0-K/fw-ams/releases/latest).
3. fw-ams starts in the tray. Under Settings you can switch on "Start with the system".

> [!IMPORTANT]
> The installer is not code-signed (yet). Windows SmartScreen therefore shows a warning:
> **More info → Run anyway**. The SHA-256 checksums are in `SHA256SUMS.txt` of the release.

**Optional for CPU tuning:** under Advanced the app guides you through the setup: install
[PawnIO](https://pawnio.eu) (signed driver, successor of WinRing0), then "Install helper service"
(one admin prompt).

### Linux

Packages for Debian/Ubuntu (`.deb`), Fedora/openSUSE (`.rpm`) and everything else (`.AppImage`) are
on the [releases](https://github.com/M-0-K/fw-ams/releases/latest) page.

```sh
sudo apt install ./fw-ams_<version>_amd64.deb      # Debian, Ubuntu
sudo dnf install ./fw-ams-<version>-1.x86_64.rpm   # Fedora
```

Access to the embedded controller needs the kernel module `cros_ec_lpcs` (Linux 5.19 and later)
and a udev rule. `.deb` and `.rpm` install it; for the AppImage once:

```sh
echo 'KERNEL=="cros_ec", SUBSYSTEM=="chromeos", TAG+="uaccess"' | sudo tee /etc/udev/rules.d/99-fw-ams.rules
sudo udevadm control --reload && sudo udevadm trigger
```

Without EC access fw-ams shows the values from sysfs/hwmon. The advanced features are not
available on Linux yet ([porting status](docs/linux-advanced.md)).

## Safety and responsibility

- fw-ams changes **nothing** until you switch it on. Monitoring only reads.
- Charge limit and charge current set the same values as the BIOS setting or `framework_tool`.
- CPU tuning acts directly on the hardware. Too high power limits raise temperature and noise,
  too much Curve Optimizer causes crashes. fw-ams clamps all values to safe ranges, tests a new
  Curve Optimizer value for two minutes and **never** applies it automatically again after a crash.
- The helper service only accepts typed, checked values – never raw commands – and is only
  reachable by administrators and the installing user.
- Some anti-cheat systems in games complain about loaded low-level drivers like PawnIO.

Use at your own risk; there is no warranty (see [license](LICENSE)). Please report security issues
privately: [SECURITY.md](SECURITY.md).

## Reset and uninstall

fw-ams remembers every original value before it changes it and can undo everything:

- **Settings → switch off advanced features:** clear CPU profiles, power limits, Curve Optimizer and
  Windows power plan back to the previous values, original charge limit back into the EC, charge
  current unlimited, end the power saver; optionally remove the helper service. Afterwards fw-ams
  only monitors.
- **Settings → factory settings:** additionally all settings to default, remove autostart, delete
  remembered cards.
- **Uninstall the app** (Windows → Apps): does the same automatically, including the helper service
  (one admin prompt). Updates keep everything.

Every step is shown with its result. fw-ams does not remove the separately installed PawnIO
driver – uninstall it under Windows → Apps if needed.

## Privacy

fw-ams works completely locally: no telemetry, no accounts, no network connections. It only
stores:

| File | Content |
|---|---|
| `%APPDATA%\io.github.fw-ams\` or `~/.config/io.github.fw-ams/` | `settings.json` (settings), `cards.json` (remembered cards), `charge-restore.json` (charge limit before fw-ams) |
| `%ProgramData%\fw-ams\` (only with the helper service) | Tuning profiles, original power plan values, service log |

## FAQ

**"No access to the Framework EC"** – On Windows install the Framework Driver Bundle and a current
BIOS, on Linux load `cros_ec_lpcs` and set up the udev rule (see above), then log in again.

**A card is shown wrong or not at all** – Passive cards (USB-A, USB-C) are invisible to the laptop
without a device; fw-ams keeps showing them after the first certain detection. After moving cards
around, use "Forget slot" under Ports & cards. Please report wrongly mapped active cards as an
[issue](https://github.com/M-0-K/fw-ams/issues/new/choose) – with the output of `fw-ams usb`
([CLI](docs/development.md#cli)) if possible.

**A tuning value says "limited"** – BIOS or firmware do not allow this value, the hardware keeps
its own. That is not a bug in fw-ams.

**Can I add another language?** – Gladly. Texts are kept as German/English pairs next to the code
(`tr("…", "…")`); see [docs/development.md](docs/development.md) and
[CONTRIBUTING.md](CONTRIBUTING.md).

## Contributing

Bug reports, measurements from other models and pull requests are welcome – see
[CONTRIBUTING.md](CONTRIBUTING.md) and [docs/development.md](docs/development.md) (building,
structure, CLI, calibrating slots). The developer documentation is in German.

## License

Copyright © 2026 Moritz Kockert and contributors.

fw-ams is free software: you can redistribute it and/or modify it under the terms of the
[GNU General Public License](LICENSE), version 3 or (at your option) any later version. It comes
without any warranty.

Third-party components and their licenses: [THIRD-PARTY.md](THIRD-PARTY.md).
