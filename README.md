# HyprMC

**English** · [Русский](README.ru.md)

![Version](https://img.shields.io/badge/version-0.1.0--alpha.1-orange)
![License](https://img.shields.io/badge/license-GPL--3.0-blue)
[![Build packages](https://github.com/JstexKU/HyprMC/actions/workflows/build-packages.yml/badge.svg)](https://github.com/JstexKU/HyprMC/actions/workflows/build-packages.yml)

**A native monitor and configuration manager for Hyprland, written in Rust with GTK4.**

HyprMC brings display layout management, configuration inspection and backups together in a graphical interface and a command-line utility. It is designed to work with your existing Hyprland configuration rather than require a particular desktop shell or distribution.

> **Alpha software:** keep a backup of your configuration. Review generated rules before saving them permanently.

## Features

- Visual monitor arrangement with resolution, refresh rate, scaling and rotation controls.
- Temporary application of display changes with confirmation and rollback.
- Synchronization with the current Hyprland monitor state.
- Configuration discovery and inspection, including candidate modules and monitor rules.
- Monitor rule export in Lua and legacy Hyprland `.conf` formats.
- Configuration file backups, restoration and configuration archives.
- Graphical interface and CLI in a single executable.

## Installation

Download the appropriate package from [Releases](https://github.com/JstexKU/HyprMC/releases) when published, or obtain development artifacts from [GitHub Actions](https://github.com/JstexKU/HyprMC/actions/workflows/build-packages.yml).

| Target | Architecture | Package |
| --- | --- | --- |
| Arch Linux | x86_64 | `.pkg.tar.zst` |
| Debian 13 | amd64, arm64 | `.deb` |
| Fedora 43 | x86_64, aarch64 | `.rpm` |

This table describes the CI build targets, not a guarantee of runtime compatibility. Arch Linux installation has been tested locally; Debian and Fedora installation and ARM runtime compatibility still require validation. Hyprland must be available on the target system.

Run the appropriate command in the directory containing the downloaded package (replace the example filename with the actual filename):

```sh
# Arch Linux
sudo pacman -U ./hyprmc-package.pkg.tar.zst

# Debian
sudo apt install ./hyprmc-package.deb

# Fedora
sudo dnf install ./hyprmc-package.rpm
```

## Build from source

Requirements: Rust and Cargo, GTK4 development libraries, a C toolchain, pkg-config and Git. Runtime requirements include Hyprland (`hyprctl`), GTK4, coreutils, tar and gzip.

```sh
# Arch Linux
sudo pacman -S --needed base-devel git rust gtk4

# Debian 13
sudo apt install build-essential git pkg-config libgtk-4-dev

# Fedora 43
sudo dnf install gcc gcc-c++ git gtk4-devel pkgconf-pkg-config
```

Install a current stable Rust toolchain on Debian or Fedora if needed.

```sh
git clone https://github.com/JstexKU/HyprMC.git
cd HyprMC
cargo build --release --locked
./target/release/hyprmc gui
```

Arch users can also build a native package from the checked-out source:

```sh
cd packaging/arch
makepkg -si
```

## Usage

Run as your regular user inside an active Hyprland session. Do not launch the GUI with sudo.

```sh
hyprmc gui
```

The installed desktop entry also launches the GUI.

### Command line

| Command | Description |
| --- | --- |
| `hyprmc` | List monitors and available modes |
| `hyprmc gui` | Open the graphical interface |
| `hyprmc resolve-config` | Discover configuration candidates |
| `hyprmc inspect FILE` | Inspect a configuration file |
| `hyprmc preview-rules` | Preview Lua monitor rules |
| `hyprmc preview-config lua` | Export current monitor configuration as Lua to stdout |
| `hyprmc preview-config conf` | Export current monitor configuration as legacy conf to stdout |
| `hyprmc backup-create FILE` | Back up a file |
| `hyprmc backup-list` | List backups |
| `hyprmc backup-archive ROOT_CONFIG` | Create a configuration archive |
| `hyprmc backup-restore FILENAME --yes` | Restore a backup |
| `hyprmc backup-delete FILENAME --yes` | Delete a backup |

Example: export rules to a separate file for review.

```sh
hyprmc preview-config lua > monitor-preview.lua
```

## Configuration and safety

Hyprland can load monitor rules from several files. Later rules or external monitor-management daemons may override changes made by HyprMC. Prefer a single authoritative monitor configuration, such as an existing `monitors.lua` or `monitors.conf`.

- Disable conflicting automatic display managers if they overwrite your layout.
- Inspect the active configuration and its includes before replacing any file.
- Preserve unrelated monitor settings, including color management and HDR options.
- Review exports before installing them: generated monitor rules are not a complete copy of all Hyprland settings.

Configuration discovery is best-effort; dynamically loaded Lua modules may require manual inspection. HyprMC is not a replacement for automatic hotplug/profile-switching daemons.

## Development

```sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
```

Report bugs through [GitHub Issues](https://github.com/JstexKU/HyprMC/issues). Include your distribution, Hyprland version, HyprMC version, reproduction steps and relevant monitor information (`hyprctl monitors all -j`). Remove private information before posting logs.

## License

GNU General Public License v3.0 only (GPL-3.0-only). See [LICENSE](LICENSE).
