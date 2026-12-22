<div align="center">
  <img src="assets/icons/logo.png" width="84" alt="">

# VibeKey

A Vietnamese input method for Windows, written in Rust.

[![Latest release](https://img.shields.io/github/v/release/2techy/vibe-key?label=VibeKey&color=0078D4)](https://github.com/2techy/vibe-key/releases/latest)
![Windows 10 / 11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4)
[![MIT](https://img.shields.io/badge/License-MIT-238636)](LICENSE)

**English** · [Tiếng Việt](README.vi.md)

[**Microsoft Store**](https://apps.microsoft.com/detail/9pj4sgj4sw4r) ·
[**Download installer**](https://github.com/2techy/vibe-key/releases/latest) ·
[Website](https://vibekey.2techy.dev/) ·
[Documentation](docs/en/README.md) ·
[Report a bug](https://github.com/2techy/vibe-key/issues)

</div>

![Typing Tieengs Vieetj in Telex produces Tiếng Việt](assets/readme/telex.gif)

## Features

- **Vietnamese input** with Telex, Simple Telex and VNI. Choose traditional
  or modern tone placement for words like **hòa** and **hoà**.
- **Smart Restore** keeps recognized email addresses, paths and code
  identifiers literal. Press `Esc` to restore a word manually.
- **App profiles** let you type Vietnamese in chat and English in your editor.
- **Text expansion** turns abbreviations such as `ko` into **không** when you
  press Space, even in English mode.
- **Local processing** keeps typing on your device. [Diagnostics](docs/en/diagnostics.md)
  are optional and disabled by default.

## Installation

Choose one channel for Windows 10 or 11.

| Channel | How to install |
| --- | --- |
| [Microsoft Store](https://apps.microsoft.com/detail/9pj4sgj4sw4r) | Select **Install**. The Store manages updates. |
| [Standalone installer](https://github.com/2techy/vibe-key/releases/latest) | Under **Assets**, choose the `x64` installer for Intel or AMD, or `arm64` for Windows on Arm. |

## Quick start

Open **Input** in VibeKey, select **Vietnamese** and choose your typing
method. Open Notepad and try the examples below. Press Space after each example.

| Method | Keys | Result |
| --- | --- | --- |
| Telex or Simple Telex | `tooi` | tôi |
| Telex or Simple Telex | `Tieengs Vieetj` | Tiếng Việt |
| VNI | `to6i` | tôi |
| VNI | `Tie6ng1 Vie6t5` | Tiếng Việt |

Press `Ctrl+Shift` to switch between Vietnamese and English. Use
`Ctrl+Alt+V` to open Settings. Closing Settings leaves VibeKey running
in the system tray.

## Documentation

- [Choose a typing method and customize input](docs/en/getting-started.md)
- [Configure shortcuts](docs/en/windows/shortcuts.md) and [import abbreviations](docs/en/text-expansion.md)
- [Troubleshoot typing in a specific app](docs/en/troubleshooting.md)
- [Explore the architecture and source code](docs/en/README.md#work-on-the-code)

## Development

Follow the [Windows build prerequisites](CONTRIBUTING.md#build-from-source),
then run these commands in PowerShell from the repository root.

```powershell
just install
just run
```

## Contributing

See the [contributor guide](CONTRIBUTING.md) for bug reports, tests and pull
requests. Please [report security issues privately](SECURITY.md#english).

## License

[MIT](LICENSE)
