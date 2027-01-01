<p align="center"><img src="assets/icon-128.png" width="104" alt="Stiva logo"></p>

<h1 align="center">Stiva</h1>

<p align="center"><b>A plain, fast video converter for Windows, Linux and macOS. ffmpeg does the work, you pick a preset.</b><br>
Written in Rust. Hardware encoders are listed only if they really work on your machine.</p>

<p align="center">
  <a href="https://github.com/echidistanti/stiva/releases/latest"><img src="https://img.shields.io/github/v/release/echidistanti/stiva?label=version&color=97405f" alt="Latest release"></a>
  <a href="https://github.com/echidistanti/stiva/releases"><img src="https://img.shields.io/github/downloads/echidistanti/stiva/total?label=downloads&color=97405f" alt="Total downloads"></a>
  <a href="https://github.com/echidistanti/stiva/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/echidistanti/stiva/ci.yml?branch=main&label=CI&color=97405f" alt="CI status"></a>
  <img src="https://img.shields.io/badge/Windows%20%7C%20Linux%20%7C%20macOS-97405f" alt="Windows, Linux and macOS">
  <img src="https://img.shields.io/badge/Rust-GPUI-97405f" alt="Built with Rust and GPUI">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-97405f" alt="MIT license"></a>
</p>

<p align="center">
  <img src="docs/editor.png" alt="Stiva with a video open: the file on the left, the presets on the right">
</p>

<div align="center">

### Download

| | Stiva 0.7.0 |
| --- | --- |
| **Windows, installer (recommended)** | [stiva-0.7.0-windows-x64-setup.exe](https://github.com/echidistanti/stiva/releases/download/v0.7.0/stiva-0.7.0-windows-x64-setup.exe) |
| **Windows, portable** | [stiva-0.7.0-windows-x64.7z](https://github.com/echidistanti/stiva/releases/download/v0.7.0/stiva-0.7.0-windows-x64.7z) |
| **Linux, AppImage** | [stiva-0.7.0-linux-x86_64.AppImage](https://github.com/echidistanti/stiva/releases/download/v0.7.0/stiva-0.7.0-linux-x86_64.AppImage) |
| **macOS, Apple Silicon** | [stiva-0.7.0-macos-arm64.zip](https://github.com/echidistanti/stiva/releases/download/v0.7.0/stiva-0.7.0-macos-arm64.zip) |

[All releases](https://github.com/echidistanti/stiva/releases) · [What each file does](#install) · [Requirements](#requirements)

</div>

> [!IMPORTANT]
> Stiva is not code signed, so the first start asks for a confirmation. On Windows press *More info → Run anyway*; on macOS [install it with one command](#macos-from-the-terminal) and nothing is asked. It is published only here, on [GitHub Releases](https://github.com/echidistanti/stiva/releases).

<table align="center">
  <tr>
    <td align="center" width="25%"><h3>11</h3>built-in presets<br><sub>plus your own, as JSON files</sub></td>
    <td align="center" width="25%"><h3>7</h3>output formats<br><sub>MP4, MKV, WebM, MP3, M4A, Opus, FLAC</sub></td>
    <td align="center" width="25%"><h3>5</h3>hardware encoder families<br><sub>AMF, NVENC, QSV, VA-API, VideoToolbox</sub></td>
    <td align="center" width="25%"><h3>0</h3>accounts or telemetry<br><sub>free and open source</sub></td>
  </tr>
</table>

## Fill the queue and leave

Add files, press **Encode**, go and do something else. **Pause**, **Stop** and **Run again** are always at hand, one step gives every waiting file another preset, and the queue survives closing the program. At the end Stiva can do nothing, open the folder, close itself, sleep or shut down.

<p align="center">
  <img src="docs/queue.png" width="48%" alt="The queue with three files waiting">
  &nbsp;
  <img src="docs/encoding.png" width="48%" alt="The first of three files being encoded">
</p>

<sub>Screenshots are rendered on Linux, with made-up file names. The Windows window is the same.</sub>

## Why Stiva

I wanted a converter that stays close to ffmpeg without making me write command lines: open a file, pick a preset, press Encode.

- **Presets first.** Eleven cards grouped by purpose: web and mobile, storage, other formats, audio only. **Customize** opens the full ffmpeg settings under them.
- **Hardware encoders that were tried.** Stiva runs a short test with each one, looks at the picture that comes out and lists only those that pass. [What each needs](#hardware-encoders).
- **Full control when you want it.** Quality, bitrate or target file size with two passes, 8-bit and 10-bit, tune and film grain for SVT-AV1, extra ffmpeg options for every encoder.
- **Picture filters.** Size limit, crop (auto or manual), rotate, flip, deinterlace, detelecine, denoise, sharpen, grayscale and a free ffmpeg filter field.
- **Audio, subtitles, chapters.** AAC, MP3, Opus, Vorbis, AC-3, FLAC, copy or none, in mono, stereo or 5.1. Keep the tracks you want, let the chapters travel in MKV, encode only a stretch of the file.
- **Track rules for every file.** Say once which audio and subtitle languages to keep (`ita, eng`), whether to leave out commentary tracks and whether to keep only forced subtitles: every file you open, or add with others, gets its tracks chosen that way, and *Apply to queue* chooses again for the files already waiting.
- **Light or dark.** The window follows the system, or stays as you choose in *Options*, with seven accent colors to pick from.
- **At home on each system.** Drag and drop, on Wayland too, paths pasted with `Ctrl+V` and a notification at the end. Windows also gets taskbar progress and a per-user installer, Linux an AppImage that updates, macOS its own window frame.

## Supported formats

Stiva reads anything ffmpeg reads. It writes MP4, MKV, WebM, MP3, M4A, Opus and FLAC.

| Video | Software | Windows | Linux | macOS | 10-bit |
| --- | :---: | :---: | :---: | :---: | :---: |
| **H.264** | x264 | AMF, NVENC, QSV | VA-API, NVENC, QSV | VideoToolbox | Software only |
| **H.265 / HEVC** | x265 | AMF, NVENC, QSV | VA-API, NVENC, QSV | VideoToolbox | Yes |
| **AV1** | SVT-AV1 | AMF, NVENC, QSV | VA-API, NVENC, QSV | - | Yes |
| **VP9** | libvpx | - | - | - | Software only |

<sub>Hardware columns depend on your chip and driver. AV1 needs a recent one.</sub>

## Install

- **`stiva-<version>-windows-x64-setup.exe`**: installs for your user only, no administrator rights. Start menu entry, optional desktop shortcut. On uninstall it asks whether to remove Stiva's data too; it never touches your videos.
- **`stiva-<version>-windows-x64.7z`**: portable, a single `stiva.exe`.
- **`stiva-<version>-macos-arm64.zip`**: `Stiva.app` for Macs with Apple Silicon (M1 and later). Unzip it and move `Stiva.app` to *Applications*. It has no Apple developer signature, so the first start is refused: open *System Settings → Privacy & Security*, scroll to the line about Stiva and press *Open Anyway*. That is needed once. There is no update notice on macOS; download the next release by hand.
- **`stiva-<version>-linux-x86_64.AppImage`**: one file for Linux. `chmod +x` it and run it; nothing is installed. It carries its update information (GitHub releases, `gh-releases-zsync`), so Gear Lever, AppImageUpdate and similar tools tell you when a newer release is out and download only what changed; the `.zsync` file beside it on the release is what they read.

### macOS, from the Terminal

A file downloaded with `curl` is not marked as coming from the internet, so macOS opens the app without the *Open Anyway* step. Paste this in the Terminal:

```sh
v=0.7.0
curl -fLO "https://github.com/echidistanti/stiva/releases/download/v$v/stiva-$v-macos-arm64.zip"
ditto -x -k "stiva-$v-macos-arm64.zip" /Applications
```

The same three lines with a newer version update it.

### ffmpeg

On Windows, Stiva downloads it from [gyan.dev](https://www.gyan.dev/ffmpeg/builds/) on first start, verifies its SHA-256 and unpacks it. On Linux and macOS it never downloads without asking: if your system already has ffmpeg (on a Mac, also the one from Homebrew) it offers to use that one, and otherwise (or if you prefer) it offers a full build, checked against its SHA-256: on Linux from [FFmpeg-Builds](https://github.com/FFmpeg-Builds/FFmpeg-Builds), about 150 MB; on macOS the signed Apple Silicon build by [Martin Riedl](https://ffmpeg.martin-riedl.de), about 60 MB. Everywhere you can point to your own folder: *Options → ffmpeg*.

### Requirements

A 64-bit system and a window of 900 × 600 or larger; a few hundred MB for a downloaded ffmpeg. Hardware encoding needs a card and driver that support it.

- *Windows 11.* Windows 10 may work; I have not checked. The window is drawn with Direct3D 11.
- *macOS 12 or newer, Apple Silicon.* Intel Macs are not supported. The window is drawn with Metal.
- *Linux, x86-64.* A distribution with glibc 2.35 or newer (Ubuntu 22.04, Debian 12, Fedora 36 or later), X11 or Wayland, a driver for Vulkan or, failing that, OpenGL (Mesa is fine for both), and `xdg-desktop-portal` for the file dialogs, which every mainstream desktop has. The program also needs `libxcb`, `libxkbcommon` and `libxkbcommon-x11` (`libxkbcommon-x11-0` on Debian and Ubuntu) to start, on Wayland too; most desktops have them already. AppImages need FUSE 2 (`libfuse2`; on Ubuntu 24.04 `libfuse2t64`), or start it with `--appimage-extract-and-run`.

## Using it

1. Open one or more files: *Open files*, `Ctrl+O`, paths copied in your file manager and pasted with `Ctrl+V`, drag and drop, or `stiva file.mp4` from the command line (the AppImage takes it as an argument too).
2. Pick a preset card. For anything the presets do not cover, open *Customize* and adjust its tabs (*Output, Video, Audio, Filters*, and *Tracks* for the track rules, which hold for every preset); it remembers whether you left it open, and a card that no longer matches says *Modified*. Every option explains itself in a line.
3. Check *Save to* (default `Videos\Stiva` or `~/Videos/Stiva`, or next to the source).
4. *Encode*, or *Add to queue* and open the next file. Several files at once go straight to the queue with the preset that is chosen and the tracks the rules pick; a file without the languages asked keeps its default audio track and no subtitles, and Stiva says how many there were. The button names what it takes: with files waiting it reads *Encode this file and 3 waiting*. The *File* and *Queue* tabs at the top switch between the file you are setting up and the queue.
5. While a file is being encoded, *Pause* takes the corner where *Encode* was; *Stop* sits to its left and asks before it throws the unfinished file away.

If the output name is taken, Stiva adds a number; *Options* can overwrite, skip or ask instead. Shortcuts: `Ctrl+O` open, `Ctrl+V` open the paths on the clipboard, `Ctrl+Enter` encode, `Space` pause and resume, `Ctrl+,` options, `Ctrl +` and `Ctrl −` for larger or smaller text (`Ctrl 0` goes back; *Options* has buttons for it too). On macOS every `Ctrl` is `⌘`; there the Finder copies a file's name rather than its path, so drag the files in, or copy them with `⌥⌘C` (*Copy as Pathname*) before `⌘V`.

**Presets:** Web 1080p, Web 720p, Mobile 480p, Storage 1080p, Storage 720p, Archive H.265 10-bit, Small AV1 10-bit, WebM VP9 1080p, Music MP3 192, Music AAC 192, Lossless FLAC. Under *Customize*, *Save as…* keeps your own (they appear under *Your presets*); *More* exports, imports or deletes them.

**When done:** sleep and shut down wait 15 and 60 seconds with *Cancel* and *Now*, run only if something was actually finished, and never force other programs. The choice is not remembered between runs. On Linux they ask systemd-logind, as the desktop's own power menu does; if the system wants a password for it (somebody else is logged in), Stiva says it could not. On macOS sleep goes through `pmset`, and *Shut down* asks System Events, as the Apple menu does; the first time macOS asks whether Stiva may control System Events.

## Hardware encoders

When Stiva starts it runs a short test encode with every hardware encoder and lists only the ones that worked. The test goes further than starting the encoder: the encode is written to an MP4, read back and compared with the test picture, because a graphics chip can finish an encode without any error and still write garbage. An encoder whose picture is garbage is not offered. `logs/encoders.txt` (in the data folder) keeps what each test said and, for VA-API, which graphics device it used, so a missing encoder can be traced.

| System | Encoders | What they need |
| --- | --- | --- |
| Windows | AMD AMF, NVIDIA NVENC, Intel QSV | the card and its current driver |
| Linux, AMD or Intel graphics | VA-API (H.264, HEVC, AV1) | `libva` and your distribution's video driver |
| Linux, NVIDIA | NVENC | NVIDIA's own driver (not nouveau) |
| Linux, Intel | QSV | the oneVPL runtime; VA-API is the easier route |
| macOS, Apple Silicon | VideoToolbox (H.264, HEVC) | nothing: it is part of the system |

All three codecs are offered where the chip has them (VideoToolbox has no AV1 encoder); 10-bit only for HEVC and AV1. AMF is not offered on Linux in practice (it needs AMD's proprietary runtime); use VA-API there.

## Workspace layout

| Path | Contents |
| --- | --- |
| `src/app.rs` | state and queue runner |
| `src/view/` | the window (GPUI), one file for each region: top bar, source, settings, queue, bottom bars, questions, first start |
| `src/controls.rs`, `icons.rs`, `skin.rs`, `brand.rs` | the controls with Stiva's measures; the icons in the buttons; the colours and shapes shared with my other apps; the accent and the mark |
| `src/encode.rs`, `model.rs`, `filters.rs` | the ffmpeg command line, the settings it comes from, the filter chain |
| `src/caps.rs`, `probe.rs` | which encoders really start; reading files with ffprobe |
| `src/presets.rs`, `queue.rs`, `settings.rs` | presets, queue and settings, as JSON |
| `src/after.rs`, `platform.rs` | *When done*; notification, taskbar, sleep, shutdown and *Show in folder* (Windows Runtime or D-Bus) |
| `src/deps.rs`, `strings.rs` | finding, downloading and checking ffmpeg; every user-visible text |
| `installer/`, `packaging/`, `.github/workflows/` | the Inno Setup script; the AppImage script and desktop entry, the Mac app script and `Info.plist`; CI, release, installer and screenshot workflows |

## Building from source

A recent stable Rust; the releases use the newest. On Windows also the Windows SDK, whose `fxc.exe` compiles the shaders of the window, so the exe has to be built on Windows. On macOS the command line tools (`xcode-select --install`) are enough, without Xcode: there the shaders are compiled when the program starts.

```sh
cargo run                                              # debug build, Windows or Linux
STIVA_FFDIR=/usr/bin cargo test                        # tests; the folder must hold ffmpeg and ffprobe
cargo build --release                                  # on Windows (MSVC), as the releases are built
packaging/linux/build-appimage.sh 0.8.0                # on Linux, after cargo build --release: dist/stiva-0.8.0-linux-x86_64.AppImage
packaging/macos/build-app.sh 0.8.0                     # on macOS, after cargo build --release: dist/stiva-0.8.0-macos-arm64.zip
```

Without ffmpeg, the tests that encode skip themselves. On Linux the window needs a few development packages to build; on Debian and Ubuntu:

```sh
sudo apt install libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libx11-xcb-dev libfontconfig-dev
```

**Releases are built by GitHub.** Publishing a release with a new tag starts `release.yml`, which builds `stiva.exe` on a Windows runner and attaches the `.7z`, builds the AppImage on Ubuntu 22.04 and attaches it with its `.zsync` file, builds the Mac app on an Apple Silicon runner and attaches its zip, then `installer.yml` builds the setup with [Inno Setup](https://jrsoftware.org/isinfo.php) and attaches it. `ci.yml` builds all three on every push, runs the tests and checks the formatting; its artifacts are the exe, the AppImage and the zipped Mac app, kept for a week. `screenshots.yml` (*Actions → Screenshots → Run workflow*) starts Stiva on a virtual display with made-up videos, drives it with `xdotool` through `.github/screenshots.sh`, and keeps the images for a week, ready to copy into `docs/`.

## Contributing

Bug reports are welcome. Please include the Stiva version, your system (Windows version, or Linux distribution and desktop, X11 or Wayland), the graphics card and driver, what you did and expected, and the job's log (*Log* panel, or the `logs` folder; `encoders.txt` for a missing encoder), with anything private removed. For a pull request, keep it small and make sure `cargo fmt` and the tests pass, user-visible texts live in `src/strings.rs`, and code for one system sits behind `#[cfg(windows)]`, `#[cfg(target_os = "linux")]` or `#[cfg(target_os = "macos")]` with the other systems covered.

## Privacy

No accounts, no telemetry, no update check. The only network request is the ffmpeg download, and on Linux and macOS only if you ask for it. Stiva starts ffmpeg directly (never through a shell). Beyond that it uses `shutdown.exe` for *Shut down* on Windows and `xdg-open` on Linux to open a folder; the notification, sleep, shutdown and showing a file in the file manager go over D-Bus. On macOS it uses `open`, `osascript` (the notification and *Shut down*) and `pmset` (*Sleep*).

Everything lives in `%LOCALAPPDATA%\Stiva` on Windows, `~/Library/Application Support/Stiva` on macOS and `~/.local/share/stiva` on Linux: `settings.json`, `presets/`, `queue.json`, `bin/` (a downloaded ffmpeg), `logs/` (one per encode, plus `encoders.txt`). On Windows one registry key, `HKCU\Software\Classes\AppUserModelId\Stiva`, gives the notification its name and icon.

## Acknowledgements

[ffmpeg](https://ffmpeg.org) does all the encoding; it is downloaded, not bundled, and has its own licence (GPL v3 for the full builds used, from gyan.dev, [FFmpeg-Builds](https://github.com/FFmpeg-Builds/FFmpeg-Builds) and [Martin Riedl](https://ffmpeg.martin-riedl.de)). The window is built with [GPUI](https://gpui.rs), [GPUI Component](https://github.com/longbridge/gpui-kit) (both Apache 2.0) and icons from [Lucide](https://lucide.dev) (ISC). Built also with [rfd](https://github.com/PolyMeilex/rfd), [ureq](https://github.com/algesten/ureq), [serde](https://serde.rs), [sevenz-rust2](https://github.com/hasenbanck/sevenz-rust2), [zbus](https://github.com/z-galaxy/zbus), [windows-rs](https://github.com/microsoft/windows-rs), [Inno Setup](https://jrsoftware.org/isinfo.php) and [appimagetool](https://github.com/AppImage/appimagetool).

## Author & License

- **Author:** [echidistanti](https://github.com/echidistanti)
- **License:** [MIT](LICENSE)
