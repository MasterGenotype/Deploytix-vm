# Building Deploytix-vm

Deploytix-vm is a Rust project built with Cargo. It produces two binaries:

| Binary | Description | Feature flag |
|---|---|---|
| `deploytix-vm` | CLI installer / interactive wizard | *(none — always built)* |
| `deploytix-vm-gui` | egui graphical wizard | `--features gui` |

---

## Prerequisites

- **Rust toolchain** ≥ 1.74 (edition 2021)
  ```sh
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
  ```
- **make** (GNU Make) — used for the convenience targets below
- For the GUI: a working X11 or Wayland display server and OpenGL drivers
- For static / portable builds: the `x86_64-unknown-linux-musl` cross-compilation target

---

## Quick start — install to `/usr/bin`

```sh
make install
```

This single command:

1. Compiles `deploytix-vm` and `deploytix-vm-gui` in release mode
2. Installs both binaries to `/usr/bin/`

### Custom install prefix

```sh
make install PREFIX=/usr/local
make install-cli PREFIX=$HOME/.local
```

---

## Makefile targets

| Target | What it does |
|---|---|
| `make` / `make build` | Release build of the CLI binary |
| `make gui` | Release build of the GUI binary |
| `make install` | Build both binaries and install to `$(PREFIX)/bin` |
| `make install-cli` | Build CLI and install to `$(PREFIX)/bin` |
| `make portable` | Static musl CLI build (zero runtime dependencies) |
| `make uninstall` | Remove both binaries from `$(PREFIX)/bin` |
| `make fmt` | Format source with `cargo fmt` |
| `make lint` | Run `cargo clippy --all-features -D warnings` |
| `make test` | Run `cargo test --all-features` |
| `make clean` | Remove the `target/` directory |

---

## Manual Cargo commands

```sh
# CLI — debug
cargo build

# CLI — release
cargo build --release

# GUI — release
cargo build --release --features gui

# Static portable binary (musl)
rustup target add x86_64-unknown-linux-musl
cargo build --release --target x86_64-unknown-linux-musl
# Or via the cargo alias:
cargo portable
```

---

## Release profile

| Setting | Value | Effect |
|---|---|---|
| `opt-level` | `"z"` | Optimise for binary size |
| `lto` | `true` | Link-time optimisation (cross-crate inlining) |
| `codegen-units` | `1` | Single codegen unit for maximum LTO effectiveness |
| `panic` | `"abort"` | Removes unwinding code, shrinks binary |
| `strip` | `true` | Strips debug symbols from the output binary |

---

## Feature flags

| Flag | Adds |
|---|---|
| `gui` | `eframe` + `egui` for the graphical wizard (`deploytix-vm-gui`) |

Enable with `--features gui` (or `--all-features` during testing).

---

## Linting and formatting

```sh
make fmt      # auto-format
make lint     # clippy with -D warnings
```

CI should run both before merging.

---

## Uninstalling

```sh
make uninstall
```

Removes `deploytix-vm` and `deploytix-vm-gui` from `$(PREFIX)/bin`.
