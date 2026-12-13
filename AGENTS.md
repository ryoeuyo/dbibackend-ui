# Repository Guidelines

## Project Structure

DBI 3D is a Rust desktop application built with GPUI. Keep `src/main.rs` minimal. Put window setup, rendering, and interaction in `src/ui.rs`. Keep blocking USB operations in `src/usb.rs` off the UI thread. File discovery, DBI0 protocol handling, and transport-independent tests live in `src/lib.rs`.

## Development Commands

Run commands from the repository root. The tested environment uses Rust 1.90 and Xcode Command Line Tools on Apple Silicon.

- `cargo run --locked` opens the GUI. Append `-- /path/to/titles` to preload a directory.
- `cargo fmt --check` checks formatting.
- `cargo clippy --locked --all-targets -- -D warnings` checks all targets for warnings.
- `cargo test --locked` runs the protocol tests.

## Style and Testing

Use rustfmt defaults, four-space indentation, snake_case functions, and UpperCamelCase types. Keep button labels in Russian and logs, status messages, and errors in English. Commit Cargo.lock alongside dependency changes.

Add descriptive `#[test]` functions to the tests module in `src/lib.rs`. Use the mock transport and temporary directories for protocol tests. Cover malformed requests, duplicate filenames, and transfers crossing the 1 MiB boundary. Only serve files from the last advertised catalog. No coverage threshold is configured.

## macOS Packaging

Run `./scripts/macos.sh icon` after changing `data/darwin/icon.swift`. Commit the regenerated `DBI.icns`. Use `./scripts/macos.sh bundle` to build and verify the locally signed app under `target/`. The `install` argument also copies it into `~/Applications`. The app version comes from Cargo.toml.

## Commits and Pull Requests

Follow the existing short imperative commit style, such as `Fix empty title list for XCI files`. Describe the behavior change, link related issues, and list checks performed. Include screenshots for visual changes. For USB changes, record the host OS and DBI version or state that hardware testing is pending.
