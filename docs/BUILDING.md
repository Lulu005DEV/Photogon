# Building Photogon

It is all Rust, with a few libraries in C that are built along. The newest stable Rust from
<https://rustup.rs> does.

```
cargo run --release -p photogon
```

## On Windows

Install Rust from <https://rustup.rs> (it will ask for the Microsoft C++ build
tools), then in PowerShell:

```powershell
./scripts/build-windows.ps1
```

This tests, builds and writes the installer to `dist/`. To just run it:

```powershell
cargo run --release -p photogon
```

## On Linux

`cargo build --release -p photogon` needs a C compiler and nothing else. For the downloads,
`scripts/build-linux.sh` links against an old glibc, so that the program starts on older systems
too, and `scripts/package-linux.sh` makes the `.deb`, the `.rpm` and the AppImage.

## On a Mac

`cargo build --release -p photogon` should do; it was not tried. The download is made on Ubuntu,
see below.

## Checks

`scripts/check.sh` runs formatting, Clippy with warnings as errors, all tests,
the 250-line file limit and a launch check (Linux; needs `xvfb`).

`scripts/cross-windows.sh` builds the Windows program on Ubuntu.
`scripts/build-macos.sh` builds the Mac programs on Ubuntu, without Apple's SDK, and
`scripts/package-macos.sh` makes `Photogon.app` from them. `scripts/check-macos.sh`
only type-checks the code for a Mac.

`scripts/references.sh` fetches the PSD files that Photogon is measured against, and
`scripts/compare.sh --out some/folder` writes a table and pictures of the differences
(see `crates/compare/SOURCES.md` and `RESEARCH.md`). `scripts/check.sh` includes the
measurement when the files are there. `scripts/psd/verify.py` opens PSDs written by
Photogon in five other programs.

The test programs are large: a full `scripts/check.sh` run needs about 40 GB of
free disk. Running it as `CARGO_INCREMENTAL=0 scripts/check.sh` keeps the build
folder smaller.

`scripts/licenses.py` writes `THIRD-PARTY.txt`, the list of all libraries with their licenses. Run
it after a change to `Cargo.lock`; the program shows that file in its About window.

## Where things are

| Folder | What it holds |
| --- | --- |
| `crates/core` | Documents, layers, painting, filters, files: everything without a window |
| `crates/app` | The program with its windows, tools and panels |
| `crates/ai` | The optional models that find and fill things |
| `crates/compare` | Measures the drawing against public PSD files |
| `scripts` | Building, packing and checking |
