# Contributing

Install stable Rust and the development files for GTK 4.10+ and Libadwaita 1.5+.
Run `make lint` and `make test` before submitting a change. Use `make check`
for checks that need no desktop.

For packaging changes, [build the Flatpak](README.md#build-and-install)
with `make flatpak`, then run `make smoke` in a graphical session. The test
uses a temporary installation. To also test Wine shutdown and verify the
installer download, run `make smoke SMOKE_ARGS="--sessions --online"`.

Describe what you tested and where it stopped. Report installer verification,
sign-in and messaging separately. Remove personal data from logs and screenshots.
For security concerns, follow [SECURITY.md](SECURITY.md).

## Third-party sources

`make archive` uses curl to fetch the Wine source, Arch packaging recipe,
and osslsigncode source. It verifies their checksums before including them
in `third-party/` in the source archive. When updating the Flatpak manifest,
update `flatpak/third-party-sources.sh` and the archive list in `Makefile`
together. Compare the Arch recipe's SHA-256 with `pkgbuild_sha256sum` in
the binary package's `.BUILDINFO`.
