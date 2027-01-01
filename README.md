# Photogon

A free, open-source image editor for Windows, Mac and Linux, written in Rust. It has layers, masks and adjustment
layers, brushes, text and shapes, opens and saves PSD files and develops raw photos. Everything runs on your own
computer, without an account.

[![Photogon in motion: layers, moving the sun, bending a curve, recoloring a balloon, filters](docs/pictures/trailer.webp)](docs/photogon-trailer.mp4)

**[▶ Watch the trailer with sound](docs/photogon-trailer.mp4)** (40 seconds)

## Download

**[Get the newest version](https://github.com/Lulu005DEV/Photogon/releases/latest)** and choose the file for your
computer:

| Your computer | File |
| --- | --- |
| Windows 10 or 11 | `photogon_0.4.52_x64-setup.exe` |
| Mac with macOS 11 or later, Apple silicon or Intel | `photogon_0.4.52_macos.zip` |
| Ubuntu, Debian, Linux Mint, Pop!\_OS | `photogon_0.4.52_amd64.deb` |
| Fedora, openSUSE | `photogon_0.4.52_x86_64.rpm` |
| Arch, Manjaro and most other Linux systems | `photogon_0.4.52_x86_64.AppImage` |

On Windows and Linux it needs a 64-bit Intel or AMD processor.

From 0.4.51 on, Photogon tells you when there is a new version, and on Windows, on a Mac and as an AppImage it can replace
itself. For that it asks GitHub for the newest version number once a day. It sends nothing about you or your pictures, and
you can switch it off in **Preferences > General**.

## Install

### Windows

1. Open `photogon_0.4.52_x64-setup.exe`.
2. Windows may say "Windows protected your PC", because the installer is not signed. Choose **More info**, then
   **Run anyway**.
3. Follow the steps. You do not need to be an administrator. Photogon is in the Start menu afterwards.

To remove it: **Settings > Apps**.

### Mac

1. Open `photogon_0.4.52_macos.zip` and drag **Photogon** into your **Applications** folder.
2. Open Photogon. The Mac says that Apple could not check it. Close that message.
3. Go to **System Settings > Privacy & Security**, scroll down and choose **Open Anyway**. You only do this once.

To remove it: drag Photogon to the Trash.

### Linux

**Ubuntu, Debian, Linux Mint, Pop!\_OS.** In the folder with the download:

```sh
sudo apt install ./photogon_0.4.52_amd64.deb
```

To remove it: `sudo apt remove photogon`

**Fedora:**

```sh
sudo dnf install ./photogon_0.4.52_x86_64.rpm
```

To remove it: `sudo dnf remove photogon`

**openSUSE:**

```sh
sudo zypper install --allow-unsigned-rpm ./photogon_0.4.52_x86_64.rpm
```

To remove it: `sudo zypper remove photogon`

**Arch, Manjaro and all others.** The AppImage runs without installing:

```sh
chmod +x photogon_0.4.52_x86_64.AppImage
./photogon_0.4.52_x86_64.AppImage
```

If it says that FUSE is missing, put `--appimage-extract-and-run` behind the second line. To remove it, delete the file.

## What it can do

![Photogon's window with a picture made of several layers](docs/pictures/main-window.png)

- **Layers:** groups, masks, clipping, adjustment and fill layers, layer styles, smart objects with filters, frames,
  artboards
- **Selecting:** by shape, color and edge, Object Selection, Select Subject, Select and Mask
- **Painting and retouching:** a brush engine with presets, healing, cloning, Remove, dodge and burn, gradients, patterns
- **Text and shapes:** text typed on the picture, on a path or bent; pen, shapes, Free Transform with warp and puppet warp
- **Photos:** Camera RAW, Curves, Levels, HDR and panorama merging, 8, 16 and 32 bits, CMYK and Lab, color profiles
- **Filters:** a large set with live preview, a Filter Gallery, a Blur Gallery and Liquify
- **Files:** PSD and PSB, PNG, JPEG, WebP, TIFF, GIF, BMP, TGA, AVIF, OpenEXR, Radiance HDR, iPhone photos (HEIC; not on Windows); SVG and PDF are opened as
  pictures

Finding subjects and objects works better with three models that you can download in **Preferences > Image Processing**.
They run on your computer and send nothing.

[All shortcuts](docs/SHORTCUTS.md) · [What is new](CHANGELOG.md)

## What to expect

Photogon is young. Keep copies of your pictures.

- It has mostly been tested by programs, not by people: over 2,500 tests, but few hours on real computers. The Windows
  version has not been tried on a real Windows PC yet, only in Wine.
- Some things are simpler than in other editors; the menus mark them with "(basic)".
- The code was written by an AI (Claude), directed and tried out by Lulu005DEV.

[The details](docs/DETAILS.md) say what is simple, what was never tried and what Photogon will not have. If something is
wrong, [open an issue](https://github.com/Lulu005DEV/Photogon/issues): what you did, what happened, and your system.

## Use it, change it, share it

Copyright (C) 2026 Lulu005DEV

Photogon is free software under the [GNU General Public License, version 3](LICENSE). You may use it for anything, also
for paid work. You may change it and share your own version, if you share its source under the same license. It comes
with **no warranty**. Pictures you make with it are yours.

If you share your own version, please give it another name, so that people know whose it is.

It is built with many open-source libraries: [their licenses](THIRD-PARTY.txt) and [what was learned from other
projects](NOTICE.md). [How to build it](docs/BUILDING.md).

Photogon is not made by, connected to or approved by Adobe. Adobe and Photoshop are trademarks of Adobe in the United
States and other countries.
