.DEFAULT_GOAL := help
.DELETE_ON_ERROR:

APP_ID := io.github.c0ffeeoverdose.Ploywingo
BRANCH := alpha
MANIFEST := flatpak/$(APP_ID).yml
BUILDER ?= flatpak-builder
BUILD_DIR := .work/flatpak-build
REPO := .work/repo
BUILD := $(BUILDER) --state-dir=.work/flatpak-state --default-branch=$(BRANCH)

.PHONY: help build test check lint metadata flatpak folders install install-folders run smoke archive clean

help:
	@printf '%s\n' \
	  'make build     Compile the Rust launcher for local development' \
	  'make test      Run Rust tests, metadata checks, and install safeguards' \
	  'make check     Run source checks without GTK' \
	  'make lint      Check formatting and run Clippy' \
	  'make flatpak   Build dist/Ploywingo.flatpak without installing it' \
	  'make smoke     Test the built bundle in a temporary installation' \
	  'make install   Install the verified Flatpak and folder settings app' \
	  'make install-folders  Install the optional Linux folder settings app' \
	  'make run       Launch the installed Flatpak' \
	  'make archive   Package source and verify the distribution checksums' \
	  'make clean     Remove generated packages and build output'

build:
	cargo build --locked --bin ploywingo

test: metadata
	cargo test --locked
	bash tests/install.sh

check:
	bash tests/check.sh

lint:
	cargo fmt --all --check
	rustfmt --edition 2024 --check src/show-line.rs
	cargo clippy --locked --all-targets -- -D warnings

metadata:
	desktop-file-validate data/*.desktop
	appstreamcli validate --no-net data/app.metainfo.xml

flatpak: metadata
	@test "$$(uname -m)" = x86_64 || { echo 'Ploywingo requires x86_64.' >&2; exit 1; }
	mkdir -p .work dist
	cargo vendor --locked --quiet .work/vendor
	$(BUILD) --force-clean --build-only $(BUILD_DIR) $(MANIFEST)
	mv $(BUILD_DIR)/files/libexec/launcher-tests .work/launcher-tests
	$(BUILD) --finish-only --repo=$(REPO) $(BUILD_DIR) $(MANIFEST)
	test ! -e $(BUILD_DIR)/files/libexec/launcher-tests
	flatpak build-bundle --runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo \
		$(REPO) .work/Ploywingo.flatpak $(APP_ID) $(BRANCH)
	ostree --repo=$(REPO) rev-parse app/$(APP_ID)/x86_64/$(BRANCH) > .work/commit
	rm -f dist/Ploywingo-source.tar.gz dist/Ploywingo-linux-x86_64.tar.gz
	mv .work/Ploywingo.flatpak dist/
	cd dist && sha256sum Ploywingo.flatpak > SHA256SUMS

smoke:
	bash tests/smoke-flatpak.sh $(SMOKE_ARGS)

folders:
	cargo build --release --locked --bin ploywingo-folders
	install -Dm755 "$${CARGO_TARGET_DIR:-target}/release/ploywingo-folders" .work/folders/ploywingo-folders
	install -Dm644 data/$(APP_ID).Folders.desktop .work/folders/$(APP_ID).Folders.desktop

install: folders
	bash flatpak/install.sh $(APP_ID) $(BRANCH)
	bash flatpak/install-folders.sh .work/folders

install-folders: folders
	bash flatpak/install-folders.sh .work/folders

run:
	flatpak run --user $(APP_ID)//$(BRANCH)

archive: folders
	cd dist && sha256sum -c SHA256SUMS
	bash flatpak/third-party-sources.sh
	rm -rf .work/package
	mkdir -p .work/package/flatpak .work/package/.work
	cp flatpak/install.sh flatpak/install-folders.sh .work/package/flatpak/
	cp .work/commit .work/package/.work/
	cp .work/folders/ploywingo-folders .work/folders/$(APP_ID).Folders.desktop .work/package/
	install -m755 flatpak/setup.sh .work/package/install.sh
	install -Dm644 dist/Ploywingo.flatpak .work/package/dist/Ploywingo.flatpak
	cd .work/package/dist && sha256sum Ploywingo.flatpak ../ploywingo-folders ../$(APP_ID).Folders.desktop > SHA256SUMS
	tar --owner=0 --group=0 --numeric-owner --transform='s,^,Ploywingo/,' -C .work/package \
		-czf "$(CURDIR)/dist/Ploywingo-linux-x86_64.tar.gz" install.sh flatpak .work/commit dist ploywingo-folders $(APP_ID).Folders.desktop
	tar --sort=name --owner=0 --group=0 --numeric-owner --transform='s,^,ploywingo/,' \
		-czf dist/Ploywingo-source.tar.gz README.md README.th.md README.ja.md README.zh-TW.md \
		CONTRIBUTING.md SECURITY.md LICENSE .gitignore Cargo.toml Cargo.lock \
		Makefile install.sh src data flatpak tests .github -C .work third-party/wine-11.23.tar.gz \
		third-party/wine-arch-11.23-1.tar.gz third-party/osslsigncode-2.16.tar.gz
	bash tests/archive.sh
	cd dist && sha256sum Ploywingo.flatpak Ploywingo-source.tar.gz Ploywingo-linux-x86_64.tar.gz > SHA256SUMS && sha256sum -c SHA256SUMS

clean:
	cargo clean
	rm -rf $(BUILD_DIR) $(REPO) .work/flatpak-state .work/vendor .work/third-party .work/package .work/folders
	rm -f .work/launcher-tests .work/commit .work/Ploywingo.flatpak \
		dist/Ploywingo.flatpak dist/Ploywingo-source.tar.gz dist/Ploywingo-linux-x86_64.tar.gz dist/SHA256SUMS
