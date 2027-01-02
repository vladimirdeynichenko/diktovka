<p align="center">
  <img src="docs/banner-en.png" alt="Diktovka — turns your voice into text, fully offline" width="100%">
</p>

<p align="center">
  <img src="https://img.shields.io/badge/version-0.6.0-14b8a6" alt="Version 0.6.0">
  <img src="https://img.shields.io/badge/Windows%20%C2%B7%20macOS%20%C2%B7%20Linux-555?logo=rust&logoColor=white" alt="Windows · macOS · Linux">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-2ea44f" alt="License GPL-3.0"></a>
</p>

<p align="center">
  <a href="README.md">Русский</a> · <b>English</b>
</p>

**Diktovka** turns speech into text. Press **Ctrl+~**, say what you need, press it again, and the text
appears at the cursor in your email, chat or document. A copy stays in the clipboard.

Speech is recognized on your own computer: neither the sound nor the text is sent anywhere, and no internet
connection is needed. The app is written in Rust, understands Russian and English, and can translate what you say right away.

<p align="center">
  <img src="docs/demo-en.webp" alt="Dictating an email: the text appears next to the recording icon as you speak, then gets pasted into the message" width="100%">
</p>

<p align="center"><sub>The recording icon and the text next to it are real frames of the app in real time. The message window is drawn for illustration.</sub></p>

## Features

- **One shortcut.** Ctrl+~ starts and stops recording in any app. The window you are working in stays active.
  You can change the shortcut.
- **Text as you speak.** See what the app has heard next to the icon. It corrects words while you talk and goes over
  the whole recording once more at the end, so the final text is more accurate. Turn this on in Settings.
- **Text right at the cursor.** Diktovka pastes it where you are typing and keeps a copy in the clipboard.
  You can turn this off in Settings.
- **Record while the key is held.** Works like a walkie-talkie: hold to speak, release to get the text. Turn this on in Settings.
- **A live recording icon.** The circle fills with red as your voice gets louder, so you can tell that the microphone hears you.
- **Punctuation and capital letters** are added for you.
- **Accurate English.** You can download a separate model for English speech (35 MB). By the tinyasr authors' measurements it
  makes about a quarter fewer mistakes. The button appears in Settings when the speech language is English.
- **Offline translation.** Ctrl+Shift+~ works the same way, but pastes the translation.
- **Recent texts** are kept in a list: from 10 to 100, each can be copied or deleted.
- **Interface in English and Russian**, switched in Settings.
- **Updates from the app.** Diktovka tells you about a new version and installs it when you click Update.
- **Stays out of the way.** Only a tray icon runs in the background: about 11 MB of memory on Windows and Linux, about 65 MB on macOS.

## Dictation with translation

Speak Russian, paste English. Russian to English translation is built in, and 56 more languages
can be downloaded in Settings, 14–37 MB each. Translation itself works offline.

<p align="center">
  <img src="docs/translate.webp" alt="Recording icon with an EN badge: a Russian phrase will be translated into English" width="80%">
</p>

The list keeps both the original and the translation, and each can be copied separately.
Russian reaches other languages through English, so translation into English is the most accurate.

## Screenshots

| | | |
|:---:|:---:|:---:|
| <img src="docs/list-en.webp" alt="List of recent texts"> | <img src="docs/set-en.webp" alt="Settings"> | <img src="docs/langs-en.webp" alt="Translation languages"> |
| **Recent texts** | **Settings** | **Translation languages** |

## Installation

Download the file for your system from the [latest release](../../releases/latest).

| System | File |
|---|---|
| Windows 10 and 11 | `Diktovka-…-windows-x86_64.zip` |
| macOS 11+, Apple Silicon (M1 and later) | `Diktovka-…-macos-apple-silicon.dmg` |
| macOS 11+, Intel | `Diktovka-…-macos-intel.dmg` |
| Linux x86-64 (X11 and Wayland) | `Diktovka-…-linux-x86_64.tar.gz` |

To see which processor your Mac has, open the Apple menu → About This Mac. On Intel and AMD computers,
translation needs a processor with AVX2, which almost every model since 2015 has.

<details>
<summary><b>Windows</b></summary>

1. Extract the whole archive and run `install.cmd`. No administrator rights needed.
2. If Windows shows "Windows protected your PC", click More info → Run anyway: the app is not signed.

To uninstall, open Settings → Apps → Installed apps → Diktovka.
</details>

<details>
<summary><b>macOS</b></summary>

1. Open the `.dmg` and drag Diktovka to Applications.
2. The build is not notarized by Apple, so macOS will block the first launch. Open
   System Settings → Privacy & Security and click Open Anyway.
3. When you dictate for the first time, allow access to the microphone, and to Accessibility so that the text can be pasted for you.
</details>

<details>
<summary><b>Linux</b></summary>

```sh
tar xzf Diktovka-*-linux-x86_64.tar.gz
cd Diktovka-*-linux-x86_64
./install.sh
```

No root needed: the app is installed into `~/.local`. On Wayland the system asks you to allow the shortcuts.
If it does not, assign the command `~/.local/bin/diktovka --record` in the keyboard settings
(`--record-translate` for translation). To uninstall, run `~/.local/lib/diktovka/uninstall.sh`.
</details>

## Controls

| Action | How |
|---|---|
| Start or finish dictation | Ctrl+~ |
| Dictate with translation | Ctrl+Shift+~ |
| Speak while the key is held | turn it on in Settings and hold Ctrl+~; a short press works as usual |
| Finish with the mouse | click the recording icon |
| Cancel the recording | the cross that appears when you point at the icon |
| Open the list of texts | tray icon |

## Questions and answers

<details>
<summary>Does the app send anything over the network?</summary>

Not your voice, texts or any data about you. Diktovka goes online in two cases: once a day it asks GitHub for the latest
version number, and it downloads a new version, a translation language or the English model when you click the button. You can turn off
the daily check in Settings.
</details>

<details>
<summary>Where are the settings and texts stored?</summary>

Windows: `%APPDATA%\Diktovka`, macOS: `~/Library/Application Support/Diktovka`, Linux: `~/.config/diktovka`.
Only the settings and the list of recent texts are there. Sound is never written to disk.
</details>

<details>
<summary>The text is not pasted at the cursor</summary>

- **macOS.** Allow Diktovka to control your computer in System Settings → Privacy & Security → Accessibility.
- **Linux.** Pasting works on X11. Wayland does not let apps press keys in other windows, so paste the text yourself there.
- **Windows.** The system does not allow pasting into programs that run as administrator.

The text stays in the clipboard in any case.
</details>

<details>
<summary>Diktovka does not hear the microphone</summary>

Check which microphone is selected in the app settings and whether the system allows access to it.
If the recording icon does not turn red while you speak, no sound is reaching the app.
</details>

## Building from source

You need [Rust](https://rustup.rs) (stable), a C++ compiler, and curl, gzip and zstd to download the models.
On Windows, use Git Bash and [WinLibs](https://winlibs.com) (MinGW-w64) with the `stable-x86_64-pc-windows-gnu` Rust toolchain.

```sh
bash scripts/models.sh     # speech and translation models, with checksum verification
cargo build --release
```

| System | Command | Result |
|---|---|---|
| Windows | `powershell -ExecutionPolicy Bypass -File scripts\windows\install.ps1` | installed for the current user |
| macOS | `bash scripts/macos/bundle.sh apple` or `intel` | `dist/*.dmg` |
| Linux | `bash scripts/linux/package.sh` | `dist/*.tar.gz` |

The Windows archive is built by `scripts\windows\package.ps1`. Packaging also needs Python 3, which compiles the list of licenses.

## Built with

- Speech recognition: [tinyasr](https://github.com/dkaraush/tinyasr), Apache-2.0.
- Translation: [fxtranslate](https://crates.io/crates/fxtranslate), MPL-2.0, and Mozilla's models from Firefox Translations ([download mirror](https://github.com/vladimirdeynichenko/diktovka-models)).
- Pause detection: [Silero VAD](https://github.com/snakers4/silero-vad), MIT.
- Interface: [egui](https://github.com/emilk/egui).

The licenses of all libraries and models are in every build, in `THIRD-PARTY-LICENSES.txt`.

## License

[GPL-3.0](LICENSE) © 2026 Vladimir Deynichenko
