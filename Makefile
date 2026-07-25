.PHONY: build run install uninstall clean

PREFIX ?= /usr/local
BIN_DIR = $(PREFIX)/bin
APP_NAME = komical

build:
	cargo build --release

run:
	cargo run --release

install: build
	install -d $(BIN_DIR)
	install -m 755 target/release/$(APP_NAME) $(BIN_DIR)/$(APP_NAME)

uninstall:
	rm -f $(BIN_DIR)/$(APP_NAME)

clean:
	cargo clean
