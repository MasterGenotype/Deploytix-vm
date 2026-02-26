PREFIX     ?= /usr
BINDIR     := $(PREFIX)/bin
APPDIR     := $(PREFIX)/share/applications
POLKITDIR  := /usr/share/polkit-1/actions

CLI_BIN      := target/release/deploytix-vm
GUI_BIN      := target/release/deploytix-vm-gui
GCC_BIN      := target/x86_64-unknown-linux-gnu/release/deploytix-vm
PORTABLE_BIN := target/x86_64-unknown-linux-musl/release/deploytix-vm

.PHONY: all build gui gcc portable install install-cli install-gcc install-portable uninstall clean fmt lint test

DESKTOP_FILE := deploytix-vm-gui.desktop
POLKIT_FILE  := com.deploytix-vm.gui.policy

## Default: build CLI
all: build

## Build CLI binary (release)
build:
	cargo build --release

## Build GUI binary (release)
gui:
	cargo build --release --features gui

## Build CLI binary with explicit GCC linker (glibc, dynamically linked)
gcc:
	cargo build --release --target x86_64-unknown-linux-gnu --bin deploytix-vm
	@echo "GCC binary: $(GCC_BIN)"
	@file $(GCC_BIN)

## Build portable static CLI binary (musl, zero dynamic deps)
## Prerequisites: pacman -S musl
portable:
	rustup target add x86_64-unknown-linux-musl
	cargo build --release --target x86_64-unknown-linux-musl --bin deploytix-vm
	@echo "Portable binary: $(PORTABLE_BIN)"
	@file $(PORTABLE_BIN)

## Install CLI and GUI binaries to $(BINDIR) [default: /usr/bin]
install: build gui
	sudo mkdir -p $(BINDIR) $(APPDIR)
	sudo install -m 755 $(CLI_BIN) $(BINDIR)/deploytix-vm
	sudo install -m 755 $(GUI_BIN) $(BINDIR)/deploytix-vm-gui
	@echo "Installed deploytix-vm     -> $(BINDIR)/deploytix-vm"
	@echo "Installed deploytix-vm-gui -> $(BINDIR)/deploytix-vm-gui"

## Install CLI binary to $(BINDIR)
install-cli: build
	sudo mkdir -p $(BINDIR)
	sudo install -m 755 $(CLI_BIN) $(BINDIR)/deploytix-vm
	@echo "Installed deploytix-vm -> $(BINDIR)/deploytix-vm"

## Install GCC CLI binary to $(BINDIR)
install-gcc: gcc
	sudo mkdir -p $(BINDIR)
	sudo install -m 755 $(GCC_BIN) $(BINDIR)/deploytix-vm
	@echo "Installed gcc deploytix-vm -> $(BINDIR)/deploytix-vm"

## Install portable (musl) CLI binary to $(BINDIR)
install-portable: portable
	sudo mkdir -p $(BINDIR)
	sudo install -m 755 $(PORTABLE_BIN) $(BINDIR)/deploytix-vm
	@echo "Installed portable deploytix-vm -> $(BINDIR)/deploytix-vm"

## Remove installed binaries
uninstall:
	rm -f $(BINDIR)/deploytix-vm $(BINDIR)/deploytix-vm-gui
	rm -f $(APPDIR)/$(DESKTOP_FILE)
	sudo rm -f $(POLKITDIR)/$(POLKIT_FILE)
	@echo "Uninstalled deploytix-vm and deploytix-vm-gui from $(BINDIR)"

## Format source code
fmt:
	cargo fmt

## Run linter (deny warnings)
lint:
	cargo clippy --all-features -- -D warnings

## Run tests
test:
	cargo test --all-features

## Remove build artifacts
clean:
	cargo clean
