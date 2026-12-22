# Type Vietnamese on Windows

**English** · [Tiếng Việt](../vi/getting-started.md) · [All guides](README.md)

## Install VibeKey

Choose one channel for Windows 10 or 11.

| Channel | Install | Updates |
| --- | --- | --- |
| [Microsoft Store](https://apps.microsoft.com/detail/9pj4sgj4sw4r) | Select **Install** on the product page. | Managed by Microsoft Store. |
| [Standalone installer](https://github.com/2techy/vibe-key/releases/latest) | Under **Assets**, run the file ending in `windows-x64-Setup.exe` for Intel or AMD, or `windows-arm64-Setup.exe` for Windows on Arm. | Choose **Check for updates** from the tray menu. |

Open VibeKey from Start. If you see only the tray icon, press `Ctrl+Alt+V`
to open Settings. Closing Settings leaves VibeKey running. To stop typing
support completely, right-click the tray icon and choose **Quit VibeKey**.

## Try a word

1. In **Input**, set **Input mode** to **Vietnamese** and **Typing method** to
   **Telex**.
2. Open a blank document in Notepad. Type `t`, `o`, `o`, `i` and press Space.
   You should see **tôi** followed by a space.
3. Press `Ctrl+Shift`, then type the same keys again. In English mode you
   should see **tooi**. Press `Ctrl+Shift` again to resume Vietnamese typing.

If the first word stays unchanged, start with [troubleshooting](troubleshooting.md).

## Choose a typing method

| Method | Type for **tôi** | Type for **được** | How to choose |
| --- | --- | --- | --- |
| Telex | `tooi` | `dduowcj` | A standalone `w` produces `ư`. |
| Simple Telex | `tooi` | `dduowcj` | A standalone `w` stays literal. `aw`, `ow` and `uw` still add marks. |
| VNI | `to6i` | `d9u7o7c5` | Use the number row above the letters for marks. |

For **hòa** or **hoà**, choose **Input → Tone placement**. Try `hoaf` in
Telex with **Traditional** and then **Modern**.

## Keep the original letters

- For one word, type `as` in Telex. When it becomes **á**, press `Esc`
  before Space to restore **as**. You can change this key under
  [Shortcuts](windows/shortcuts.md).
- For email addresses, paths or identifiers, expand **Input → Typing
  assistance → Restore raw input** and enable **Smart Restore** if available
  in your build. With Telex, typing `af_` changes **à** back to **af** and adds `_`.
  [Input behavior](settings.md#input-behavior) describes the limits.

## Customize everyday typing

| Goal | Where to go |
| --- | --- |
| Expand `dc` to **được** when you press Space | Turn on **Text expansion → Enable text expansion**. See [rules and import](text-expansion.md). |
| Use English in one editor | Under **Profiles → Add profile**, select the running app or its executable. Set **Language mode** to **English**. Set **Text expansion** to **Off** as well if you want abbreviations to stay literal. |
| Change the interface language | Choose **Appearance → App language**. The input mode stays the same. |
| Run after signing in without opening Settings | Under **General**, enable **Start with Windows** and disable **Open Settings on startup**. |

A profile matches the executable name. Switching modes in a profiled app
affects that window session. When you return, the profile applies again.
See [per-app settings](settings.md#per-application-overrides).
