# DBI 3D

DBI 3D is a macOS app built with Rust and GPUI. It transfers files from your Mac to a Nintendo Switch over USB using DBI. Browse your library with the arrow buttons and move the pointer over the 3D case to rotate it. The case color indicates the file format.

## How this fork differs from DBI backend

- The original DBI backend is a Python command-line server. DBI 3D uses Rust and adds a GPUI desktop interface for choosing a folder and controlling the USB session.
- The library includes an interactive 3D preview with case colors for NSP, NSZ, and XCI files.
- The macOS installer builds an app bundle with its own icon that you can launch from Finder.

The Switch still uses DBI's USB installation mode.

## Install on macOS

The build has been tested on Apple Silicon with Rust 1.90. Cargo builds libusb from source as part of the app.

1. If you haven't installed Xcode Command Line Tools, run `xcode-select --install` and wait for installation to finish.
2. Install Rust and Cargo using [rustup](https://rustup.rs/). Open a new terminal window and run `cargo --version` to verify the installation.
3. From the repository root, run the following command. The first build requires an internet connection.

```sh
./scripts/macos.sh install
```

The script builds the release version and installs the app with its icon at `~/Applications/DBI 3D.app`. You don't need administrator privileges.

## Launch, update, and uninstall

In Finder, press **⌘⇧G**, enter `~/Applications`, and open **DBI 3D**. You can also launch it from Terminal.

```sh
open "$HOME/Applications/DBI 3D.app"
```

To update, quit the app, update your local copy of the repository, and rerun the install command. To uninstall, move the app to the Trash.

## Transfer files over USB

**The Switch can access every supported file in the selected folder and its subfolders.** The arrow buttons only change the preview.

1. Click **Choose folder** (Выбрать папку). DBI 3D scans for `.nsp`, `.nsz`, and `.xci` files. Give each file a unique name, even across subfolders, so DBI can distinguish them.
2. Connect your Switch to your Mac with a USB data cable.
3. Click **Share entire folder over USB** (Открыть всю папку по USB). On your Switch, open DBI v202 or later and select USB installation.
4. Once the transfer finishes, click **Stop USB** (Остановить USB) if the session is still active.

## Development

- `cargo run --locked` launches the app from source.
- `cargo run --locked -- /path/to/titles` opens a specific folder at startup.
- `cargo test --locked` runs protocol tests with a simulated USB device.
- `./scripts/macos.sh bundle` builds `target/DBI 3D.app` without installing it. The bundle uses an ad hoc signature and has no Apple notarization.
- `./scripts/macos.sh icon` regenerates the app icon from `data/darwin/icon.swift`.
