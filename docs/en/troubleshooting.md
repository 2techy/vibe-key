# Troubleshoot typing on Windows

**English** · [Tiếng Việt](../vi/troubleshooting.md) · [All guides](README.md)

Open a blank document in Notepad and use the same input method as in the
affected app. Try [a sample word](getting-started.md#try-a-word) using the
keyboard. Comparing the two results helps narrow down the cause.

## No Vietnamese marks appear

1. Open VibeKey from Start. Right-click its tray icon and choose **Open
   settings**. In **Input**, select **Vietnamese** and check **Typing method**.
2. In VNI, use the number row above the letters. Numpad digits stay literal.
3. If another Vietnamese input method is active, pause it and repeat the
   test with a single input method.
4. If typing stopped after unlocking Windows, choose **Quit VibeKey** from
   the tray menu and reopen the app. Check **Support** for a warning.

## Only one application behaves differently

- Check **Profiles** for an entry matching the executable. A profile can
  override language mode, expansion and automatic capitalization.
- Compare a normal text editor in that app with the affected field. A browser
  address bar can automatically select a suggested suffix as you type.
- If the app runs as administrator, try a non-elevated window when possible.
  Windows can block input sent from a process with fewer privileges.
- If the problem follows a particular field, record its name and whether
  text was selected. See [Windows limitations](windows/runtime.md#limitations).

## A shortcut or abbreviation does nothing

| Symptom | Check |
| --- | --- |
| `Ctrl+Shift` does not switch modes | Try the tray icon. In **Shortcuts**, check the assigned keys and any conflict warning. Test a different combination. |
| `Esc` does not restore text | Try `as` in Telex, then press `Esc` while **á** is still the active word. Space, navigation and focus changes can end composition. |
| `dc` does not expand | Enable **Text expansion**, confirm the rule exists and press Space after `dc`. The entire visible token must match. Check the app profile as well. |
| Abbreviations expand in English | Text expansion works in both modes. Disable it globally or in the app profile. |

If the problem began after importing rules, check for [duplicate shortcuts
or extra spaces](settings.md#storage-and-recovery).

## Report a reproducible problem

Use the [issue checklist](../../CONTRIBUTING.md#report-a-typing-problem).
Include the result in Notepad. A short invented example is usually enough.
If you collect a [diagnostic report](diagnostics.md), inspect its contents
before sharing it. For a security concern, [contact the project privately](../../SECURITY.md).
