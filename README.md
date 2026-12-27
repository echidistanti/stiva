<div align="center">

<img src="assets/icon-128.png" alt="Stiva" width="96" height="96">

# Stiva

**A plain, fast video converter for Windows 11, Linux and macOS, built on ffmpeg.**

[![Release](https://img.shields.io/github/v/release/echidistanti/stiva?color=97405f)](https://github.com/echidistanti/stiva/releases/latest)
[![CI](https://github.com/echidistanti/stiva/actions/workflows/ci.yml/badge.svg)](https://github.com/echidistanti/stiva/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Platform: Windows 11, Linux and macOS](https://img.shields.io/badge/platform-Windows%2011%20%C2%B7%20Linux%20%C2%B7%20macOS-2b2d31.svg)](#install)
[![Rust](https://img.shields.io/badge/written%20in-Rust-b7410e.svg)](https://www.rust-lang.org)

<img src="docs/editor.png" alt="Stiva with a video open: the file on the left, the presets on the right" width="760">

</div>

I wanted a converter that stays close to ffmpeg without making me write command lines: open a file, pick a preset, press Encode. Stiva is that. The layout follows [VidCoder](https://github.com/RandomEngy/VidCoder), the look follows my other app [Camallo](https://github.com/echidistanti/camallo). It is a young project, and the [test notes](#what-i-have-tested) say plainly what I have and have not tried.

## Features

- **Formats in and out.** Reads anything ffmpeg reads. Writes MP4, MKV, WebM, MP3, M4A, Opus and FLAC.
- **Video encoders.** x264, x265, SVT-AV1 and VP9 in software; AMD AMF, NVIDIA NVENC and Intel QSV in hardware, plus VA-API for AMD and Intel graphics on Linux (H.264, HEVC, AV1) and VideoToolbox on Apple Silicon (H.264, HEVC). 8-bit and 10-bit. Quality, bitrate or target file size, with two passes. SVT-AV1 has tune and film grain; every encoder, hardware included, takes extra ffmpeg options. Stiva tests each encoder on the machine and shows only those that really start; [Hardware encoders](#hardware-encoders) says what each needs.
- **Audio.** AAC, MP3, Opus, Vorbis, AC-3, FLAC, copy or none; mono, stereo or 5.1; choice of tracks.
- **Picture.** Size limit, crop (auto or manual), rotate, flip, deinterlace, detelecine, denoise, sharpen, grayscale and a free ffmpeg filter field.
- **Subtitles, chapters, time range.** Keep the tracks you want, chapters travel in MKV, encode only a stretch of the file.
- **Presets.** Eleven built in, shown as cards grouped by purpose (web and mobile, storage, other formats, audio only), your own saved as small JSON files you can export and import. *Customize* opens the full ffmpeg settings under them.
- **Queue.** Add files and leave. Pause, stop, run again, give every waiting file another preset in one step. It survives closing the program.
- **When done.** Do nothing, open the folder, close Stiva, sleep or shut down.
- **System integration.** A notification at the end on every system, dropping files onto the window (on Linux both on Wayland and on X11) and pasting paths copied in a file manager with `Ctrl+V`. On Windows also progress on the taskbar button and a per-user installer; on Linux an AppImage; on macOS an app in a zip, with the system's own window frame.

<table>
<tr>
<td><img src="docs/queue.png" alt="The queue with three files waiting" width="420"></td>
<td><img src="docs/encoding.png" alt="The first of three files being encoded" width="420"></td>
</tr>
</table>

<sub>Screenshots are rendered on Linux, where I build the program, with made-up file names. The Windows window is the same.</sub>

## Install

Download from the [latest release](https://github.com/echidistanti/stiva/releases/latest):

- **`stiva-<version>-windows-x64-setup.exe`**: installs for your user only, no administrator rights. Start menu entry, optional desktop shortcut. On uninstall it asks whether to remove Stiva's data too; it never touches your videos.
- **`stiva-<version>-windows-x64.7z`**: portable, a single `stiva.exe`.
- **`stiva-<version>-macos-arm64.zip`**: `Stiva.app` for Macs with Apple Silicon (M1 and later). Unzip it and move `Stiva.app` to *Applications*. It has no Apple developer signature, so the first start is refused: open *System Settings → Privacy & Security*, scroll to the line about Stiva and press *Open Anyway*. That is needed once. There is no update notice on macOS; download the next release by hand.
- **`stiva-<version>-linux-x86_64.AppImage`**: one file for Linux. `chmod +x` it and run it; nothing is installed. It carries its update information (GitHub releases, `gh-releases-zsync`), so Gear Lever, AppImageUpdate and similar tools tell you when a newer release is out and download only what changed; the `.zsync` file beside it on the release is what they read.

**ffmpeg.** On Windows, Stiva downloads it from [gyan.dev](https://www.gyan.dev/ffmpeg/builds/) on first start, verifies its SHA-256 and unpacks it. On Linux and macOS it never downloads without asking: if your system already has ffmpeg (on a Mac, also the one from Homebrew) it offers to use that one, and otherwise (or if you prefer) it offers a full build, checked against its SHA-256: on Linux from [FFmpeg-Builds](https://github.com/FFmpeg-Builds/FFmpeg-Builds), about 150 MB; on macOS the signed Apple Silicon build by [Martin Riedl](https://ffmpeg.martin-riedl.de), about 60 MB. Everywhere you can point to your own folder: *Options → ffmpeg*.

**Requirements:** a 64-bit system and a window of 900 × 600 or larger; a few hundred MB for a downloaded ffmpeg. Hardware encoding needs a card and driver that support it.

- *Windows 11.* Windows 10 may work; I have not checked. The window is drawn with Direct3D 11.
- *macOS 12 or newer, Apple Silicon.* Intel Macs are not supported. The window is drawn with Metal.
- *Linux, x86-64.* A distribution with glibc 2.35 or newer (Ubuntu 22.04, Debian 12, Fedora 36 or later), X11 or Wayland, a driver for Vulkan or, failing that, OpenGL (Mesa is fine for both), and `xdg-desktop-portal` for the file dialogs, which every mainstream desktop has. The program also needs `libxcb`, `libxkbcommon` and `libxkbcommon-x11` (`libxkbcommon-x11-0` on Debian and Ubuntu) to start, on Wayland too; most desktops have them already. AppImages need FUSE 2 (`libfuse2`; on Ubuntu 24.04 `libfuse2t64`), or start it with `--appimage-extract-and-run`.

Stiva is not code signed. See [Troubleshooting](#troubleshooting) if Windows, macOS or your antivirus complains.

## Using it

1. Open one or more files: *Open files*, `Ctrl+O`, paths copied in your file manager and pasted with `Ctrl+V`, drag and drop, or `stiva file.mp4` from the command line (the AppImage takes it as an argument too).
2. Pick a preset card. For anything the presets do not cover, open *Customize* and adjust its tabs (*Output, Video, Audio, Filters*); it remembers whether you left it open, and a card that no longer matches says *Modified*. Every option explains itself in a line.
3. Check *Save to* (default `Videos\Stiva` or `~/Videos/Stiva`, or next to the source).
4. *Encode*, or *Add to queue* and open the next file. Several files at once go straight to the queue with the preset that is chosen. The button names what it takes: with files waiting it reads *Encode this file and 3 waiting*. The *File* and *Queue* tabs at the top switch between the file you are setting up and the queue.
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

**Problems I know of**

- **Only AV1 shows up on Fedora or openSUSE.** Their Mesa is built without H.264 and H.265 and keeps AV1, so `vainfo | grep -i enc` lists only `VAProfileAV1Profile0`. On Fedora install the full driver from RPM Fusion Free: `sudo dnf install mesa-va-drivers-freeworld` (Fedora 44) or `sudo dnf swap mesa-va-drivers mesa-va-drivers-freeworld --allowerasing` (Fedora 43 and earlier), then log out and in.
- **No VA-API encoder at all.** Either `libva` or the driver is missing (Debian and Ubuntu: `libva2` and `mesa-va-drivers`, or `intel-media-va-driver` for newer Intel), or your user may not open the graphics device: `ls -l /dev/dri` shows the `render` group, and `sudo usermod -aG render $USER` followed by a new login fixes it. The ffmpeg Stiva downloads loads `libva` from the system, so what `vainfo` shows is what Stiva gets.
- **The picture is garbage (colour blocks, flat green).** On a Radeon 780M, HEVC written to MP4 with the `hvc1` tag came out like that, while the same encode without the tag was perfect. Version 0.2.0 added the tag and was wrong on this chip; from 0.2.1 VA-API HEVC goes into MP4 without it. The price: Apple's players want `hvc1` and may refuse the file. Use MKV, or x265 in software, for files that must play there. If you still get garbage, with any codec, send me the *Log* of the job (the command is in its first lines).
- **AV1 is missing.** Older chips cannot encode it. You need RDNA3 (Radeon RX 7000 and the 780M or 760M inside recent Ryzens), Intel Arc, or NVIDIA RTX 40 and newer. H.264 and HEVC are still offered.
- **Two graphics devices (a laptop with a card and integrated graphics).** Stiva tries each `/dev/dri/renderD*` and keeps the one that passes the most tests. `encoders.txt` names it.
- **"10-bit did not pass its test".** The driver or card does not do it; 8-bit is unaffected.
- **The file is bigger than x264 or x265 would make at the same quality.** Normal for hardware encoders: they are made for speed. For archiving, use software.
- **VA-API settings.** No speed setting (drivers do not agree on one) and no two passes; quality or bitrate only. The quality number is not comparable with x264's.
- **VideoToolbox settings.** No speed setting and no two passes. VideoToolbox counts quality from 1 to 100 with 100 the best; Stiva turns the scale over so that, as everywhere else, lower is better (40 on the slider is 60 for VideoToolbox).

## Data and privacy

Everything lives in `%LOCALAPPDATA%\Stiva` on Windows, `~/Library/Application Support/Stiva` on macOS and `~/.local/share/stiva` on Linux: `settings.json`, `presets/`, `queue.json`, `bin/` (a downloaded ffmpeg), `logs/` (one per encode, plus `encoders.txt`). On Windows one registry key, `HKCU\Software\Classes\AppUserModelId\Stiva`, gives the notification its name and icon.

No accounts, no telemetry, no update check. The only network request is the ffmpeg download, and on Linux and macOS only if you ask for it. Stiva starts ffmpeg directly (never through a shell). Beyond that it uses `shutdown.exe` for *Shut down* on Windows and `xdg-open` on Linux to open a folder; the notification, sleep, shutdown and showing a file in the file manager go over D-Bus. On macOS it uses `open`, `osascript` (the notification and *Shut down*) and `pmset` (*Sleep*).

## What I have tested

**The window is new after 0.5.0.** It moved from one library (egui) to another (GPUI), with the same layout and the same functions; what does the work (ffmpeg, the queue, the presets, the settings) did not change. So far only automatic runs have used the new window: CI builds it for the three systems and starts it on Linux and macOS, and on Linux it was photographed screen by screen beside the old one, and given two videos dragged from another window in a real Wayland session (sway, without a monitor). Nobody has used it yet on a real desktop, and on Windows it has only been built. What follows was tried with the window of 0.5.0 and earlier.

I use Stiva on my own Windows 11 computer (AMD Ryzen, Radeon graphics) and have tried there: the first start and ffmpeg download, presets, the queue, pause and stop, 8-bit and 10-bit with x264, x265, SVT-AV1 and VP9, filters, bitrate, target size, two passes, subtitles, the notification, taskbar progress, every *When done* choice, the installer, and the **AMD AMF** encoders.

**Hardware encoders tried:** AMD AMF on Windows, and VA-API on Linux with one AMD integrated GPU (Radeon 780M). There AV1 and HEVC (MKV, and MP4 without the `hvc1` tag) give a sound picture; HEVC with the tag gave garbage, which 0.2.1 avoids. **Not tried: NVIDIA NVENC, Intel QSV, VA-API on Intel graphics.** Stiva offers them only when ffmpeg can start them, but I have not looked at a file they made. Reports from such machines are the most useful thing you can send me.

**Linux is new.** I build and test it in a headless Linux session: the automated tests (CI runs them with the same ffmpeg build Stiva downloads), the window under a virtual display, the AppImage (CI starts it too), unpacking the real ffmpeg build and checking it against its published checksum, and the notification and *Show in folder* calls against a stand-in D-Bus. I have since run the AppImage on one real desktop, Fedora with COSMIC on an AMD integrated GPU: it starts, downloads ffmpeg from inside the program and encodes with VA-API (see the hardware list above for what came out right). *Sleep* and *Shut down* on Linux, other desktops and distributions, and every other GPU are untried.

**macOS is the newest.** CI builds the app on Apple Silicon, runs the automated tests there with the same ffmpeg build Stiva downloads, and starts the app. I have run it on one Mac with Apple Silicon, and it works.

More than a hundred automated tests run on Linux, including real ffmpeg encodes that check the command lines produce files with the right streams, size and length.

## Troubleshooting

- **SmartScreen or Defender warns, or removes the exe.** Stiva is new and unsigned, and it downloads and unpacks a program, which heuristics look at. SmartScreen: *More info → Run anyway*. Defender: *Protection history → restore → Allow on device*, then report a false positive at [microsoft.com/wdsi/filesubmission](https://www.microsoft.com/en-us/wdsi/filesubmission). The source is here and `cargo build --release` produces the same program.
- **macOS says Stiva cannot be opened, or that Apple could not verify it.** Stiva has no Apple developer signature. Open *System Settings → Privacy & Security*, find the line about Stiva near the bottom and press *Open Anyway*, then confirm. If macOS says the app is damaged instead, the zip was unpacked by something that dropped its signature: unpack it with the Finder, or run `xattr -dr com.apple.quarantine /Applications/Stiva.app`.
- **The window stays black (Linux).** Seen on a machine without a graphics card, with the software Vulkan driver of Ubuntu 22.04 (Mesa 23.2). Start Stiva with OpenGL instead: `VK_DRIVER_FILES=/none stiva-….AppImage`.
- **ffmpeg will not download.** Check proxy or antivirus and retry, or point Stiva to your own ffmpeg folder (it needs `ffmpeg` and `ffprobe`, with `.exe` on Windows).
- **A hardware encoder is missing.** See [Hardware encoders](#hardware-encoders): what each needs, and the usual causes (Fedora's codecs, a missing `libva`, no access to the graphics device, a chip without AV1).
- **The AppImage does not start (Linux).** Most often FUSE 2 is missing: install `libfuse2` (`libfuse2t64` on Ubuntu 24.04), or run it as `./stiva-<version>-linux-x86_64.AppImage --appimage-extract-and-run`. If the terminal says that `libxkbcommon-x11.so.0` is missing, install `libxkbcommon-x11` (`libxkbcommon-x11-0` on Debian and Ubuntu). If a file dialog never opens, your desktop has no `xdg-desktop-portal`; install the one for it.
- **The system's ffmpeg lacks an encoder (Linux).** Distributions sometimes build ffmpeg without x264, x265 or SVT-AV1. *Options → ffmpeg → Download ffmpeg* fetches the full build.
- **An encode failed.** The job's *Log* panel starts with the exact ffmpeg command and ends with what ffmpeg objected to. *Run again* retries it.

## Building from source

A recent stable Rust; the releases use the newest. On Windows also the Windows SDK, whose `fxc.exe` compiles the shaders of the window, so the exe has to be built on Windows. On macOS the command line tools (`xcode-select --install`) are enough, without Xcode: there the shaders are compiled when the program starts.

```sh
cargo run                                              # debug build, Windows or Linux
STIVA_FFDIR=/usr/bin cargo test                        # tests; the folder must hold ffmpeg and ffprobe
cargo build --release                                  # on Windows (MSVC), as the releases are built
packaging/linux/build-appimage.sh 0.5.0                # on Linux, after cargo build --release: dist/stiva-0.5.0-linux-x86_64.AppImage
packaging/macos/build-app.sh 0.5.0                     # on macOS, after cargo build --release: dist/stiva-0.5.0-macos-arm64.zip
```

Without ffmpeg, the tests that encode skip themselves. On Linux the window needs a few development packages to build; on Debian and Ubuntu:

```sh
sudo apt install libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libx11-xcb-dev libfontconfig-dev
```

**Releases are built by GitHub.** Publishing a release with a new tag starts `release.yml`, which builds `stiva.exe` on a Windows runner and attaches the `.7z`, builds the AppImage on Ubuntu 22.04 and attaches it with its `.zsync` file, builds the Mac app on an Apple Silicon runner and attaches its zip, then `installer.yml` builds the setup with [Inno Setup](https://jrsoftware.org/isinfo.php) and attaches it. `ci.yml` builds all three on every push, runs the tests and checks the formatting; its artifacts are the exe, the AppImage and the zipped Mac app, kept for a week. `screenshots.yml` (*Actions → Screenshots → Run workflow*) starts Stiva on a virtual display with made-up videos, drives it with `xdotool` through `.github/screenshots.sh`, and keeps the images for a week, ready to copy into `docs/`.

## Project layout

| Path | Contents |
| --- | --- |
| `src/app.rs` | state and queue runner |
| `src/view/` | the window (GPUI), one file for each region: top bar, source, settings, queue, bottom bars, questions, first start |
| `src/controls.rs`, `skin.rs`, `brand.rs` | the controls with Stiva's measures; the colours and shapes shared with my other apps; the accent and the mark |
| `src/encode.rs`, `model.rs`, `filters.rs` | the ffmpeg command line, the settings it comes from, the filter chain |
| `src/caps.rs`, `probe.rs` | which encoders really start; reading files with ffprobe |
| `src/presets.rs`, `queue.rs`, `settings.rs` | presets, queue and settings, as JSON |
| `src/after.rs`, `platform.rs` | *When done*; notification, taskbar, sleep, shutdown and *Show in folder* (Windows Runtime or D-Bus) |
| `src/deps.rs`, `strings.rs` | finding, downloading and checking ffmpeg; every user-visible text |
| `installer/`, `packaging/`, `.github/workflows/` | the Inno Setup script; the AppImage script and desktop entry, the Mac app script and `Info.plist`; CI, release, installer and screenshot workflows |

## Contributing

Bug reports are welcome. Please include the Stiva version, your system (Windows version, or Linux distribution and desktop, X11 or Wayland), the graphics card and driver, what you did and expected, and the job's log (*Log* panel, or the `logs` folder; `encoders.txt` for a missing encoder), with anything private removed. For a pull request, keep it small and make sure `cargo fmt` and the tests pass, user-visible texts live in `src/strings.rs`, and code for one system sits behind `#[cfg(windows)]`, `#[cfg(target_os = "linux")]` or `#[cfg(target_os = "macos")]` with the other systems covered.

## Known limits

- Not code signed.
- English interface only (the installer also speaks Italian).
- Queue rows cannot be selected, so there is no `Delete` key; each row has its own remove button.
- Linux: VA-API has no speed setting (drivers do not agree on one), no progress on the taskbar or dock, and the window is drawn by Stiva (title bar included), not by the desktop.
- Text size: after a change the window grows if it has to, but how small it can be made follows the new size only from the next start.
- macOS: Apple Silicon only; notifications show under the name of Script Editor (only an app with a developer signature can post under its own); no progress on the Dock icon; no update notice.
- Windows 11 and Fedora with COSMIC are the only systems I have tried, with AMD graphics only.

## Credits

[ffmpeg](https://ffmpeg.org) does all the encoding; it is downloaded, not bundled, and has its own licence (GPL v3 for the full builds used, from gyan.dev, [FFmpeg-Builds](https://github.com/FFmpeg-Builds/FFmpeg-Builds) and [Martin Riedl](https://ffmpeg.martin-riedl.de)). The window is built with [GPUI](https://gpui.rs), [GPUI Component](https://github.com/longbridge/gpui-kit) (both Apache 2.0) and icons from [Lucide](https://lucide.dev) (ISC). Built also with [rfd](https://github.com/PolyMeilex/rfd), [ureq](https://github.com/algesten/ureq), [serde](https://serde.rs), [sevenz-rust2](https://github.com/hasenbanck/sevenz-rust2), [zbus](https://github.com/z-galaxy/zbus), [windows-rs](https://github.com/microsoft/windows-rs), [Inno Setup](https://jrsoftware.org/isinfo.php) and [appimagetool](https://github.com/AppImage/appimagetool). The layout is inspired by VidCoder; no code from it is used.

## Licence

MIT. See [LICENSE](LICENSE).
