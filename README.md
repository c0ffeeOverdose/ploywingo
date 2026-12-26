<h1 align="center">
  <img src="data/icons/ploywingo.svg" width="80" alt=""><br>
  Ploywingo — LINE for Linux
</h1>

<p align="center">Run the Windows version of LINE Messenger on Linux with Wine and Flatpak.<br>
Ploywingo is an unofficial launcher.</p>

<p align="center">
  English · <a href="README.th.md">ภาษาไทย</a> ·
  <a href="README.ja.md">日本語</a> · <a href="README.zh-TW.md">繁體中文</a>
</p>

<p align="center">
  <img src="data/first-launch.png" width="440" alt="Ploywingo offering to download the LINE installer or open a local copy">
</p>

<p align="center">
  <a href="#installation">Installation</a> ·
  <a href="https://github.com/c0ffeeOverdose/ploywingo-line-for-linux/releases">Releases</a> ·
  <a href="https://github.com/c0ffeeOverdose/ploywingo-line-for-linux/issues">Issues</a> ·
  <a href="CONTRIBUTING.md">Contributing</a>
</p>

> [!WARNING]
> **Experimental.** LINE checks for Microsoft-signed Windows libraries.
> Ploywingo signs copies of Wine’s DLLs inside its dedicated profile with a
> local certificate that uses Microsoft’s name but was not issued by Microsoft.
> A tester confirmed installation, sign-in, Thai text chat, and opening the
> attachment picker on one Linux desktop.

Ploywingo bundles Wine and fonts for Thai, Japanese, and emoji in a Flatpak.
It gives LINE its own Wine profile, separate from your other Windows apps.
The compatibility certificate and private key stay in that profile, and only
copies of Wine’s DLLs are signed. LINE or Wine updates may require a repair.

## Installation

On x86_64 Linux with X11 or XWayland, install [Flatpak](https://flatpak.org/setup/),
the GNOME 50 runtime, GTK 4, `desktop-file-utils`, and `curl`. To install the
latest published release, run:

```sh
curl -fsSL https://raw.githubusercontent.com/c0ffeeOverdose/ploywingo-line-for-linux/main/install.sh | bash
```

This downloads the latest published release, verifies its SHA256 checksum,
and installs or updates **Ploywingo** and **Ploywingo Folders** for your user.
Run the same command again to update.

Or download `Ploywingo-linux-x86_64.tar.gz` manually from
[Releases](https://github.com/c0ffeeOverdose/ploywingo-line-for-linux/releases), extract it,
and run `./Ploywingo/install.sh`. The folder settings app runs on Linux so it
can change the Flatpak permissions you select. The standalone
`Ploywingo.flatpak` contains only the launcher.

## Build and install

You’ll need x86_64 Linux, [Flatpak](https://flatpak.org/setup/) with Flathub,
and X11 or XWayland. Allow 1 GiB each for temporary files and the Wine
profile, plus space for the GNOME runtime and SDK.

<details>
<summary><strong>First build? Set up the tools and SDK</strong></summary>

Install GNU Make, stable Cargo, `flatpak-builder`, `ostree`, `pkg-config`,
`desktop-file-utils`, `appstreamcli`, and development packages for GTK 4.10+
and libadwaita 1.5+. Then run:

```sh
flatpak install --system flathub org.gnome.Platform//50
flatpak install --user flathub org.gnome.Sdk//50 org.freedesktop.Sdk.Extension.rust-stable//25.08
```

</details>

From the project directory, run:

```sh
make flatpak
make install
```

Open **Ploywingo** from your app menu. Select **Install LINE** to download
the installer from LINE or **Choose local file…** to use `LineInst.exe`.
Both options need an internet connection to verify the installer’s signature.

## Bring LINE back

If you close LINE with **×** and it keeps running, click the Ploywingo icon
in the system tray. Right-click for **Show LINE**, **Open Ploywingo**, or
**Quit…**. The tray requires a StatusNotifierItem host.

Without a tray, select **Show LINE** in Ploywingo or open Ploywingo again
from your app menu. **Hide launcher** leaves LINE running.

## Share folders with LINE

Folder sharing is off by default.

1. Close LINE and Ploywingo. Open **Ploywingo Folders** from your app menu.
2. Select folders and click **Save**. All programs in this Flatpak can read
   the selected folders. **Downloads** also allows changes and deletions.
3. Reopen LINE. In the attachment picker, choose **Linux** or **Downloads**
   from the sidebar. If you customized your shortcuts, open `C:\Linux` directly.
   To save files on Linux, choose `C:\Linux\Downloads` in **Save As**.

Clear a checkbox and save to disconnect a folder. Existing files stay in place.
The settings app manages per-user Flatpak overrides. Other permissions you
grant separately can still provide access.

## Report a problem

If LINE freezes, open Ploywingo and try **Close LINE**. **Force quit…**
can discard unsent messages. If that fails, report whether a file dialog
appeared and whether you could dismiss it.

Open **Menu → Diagnostics** and [file an issue](https://github.com/c0ffeeOverdose/ploywingo-line-for-linux/issues/new/choose)
with your Flatpak build, Linux distribution, desktop, and the last step that
worked. Leave out login codes, QR codes, and chat history.
If LINE reports `NO_SIGNATURE` or `INVALID_SIGNATURE` for a DLL, select
**Repair LINE…** to sign the profile’s Wine libraries again.

<details>
<summary>Uninstall Ploywingo or remove LINE data</summary>

To remove the launcher and keep your data, clear any folder permissions in
**Ploywingo Folders** first. Then run:

```sh
flatpak uninstall --user io.github.c0ffeeoverdose.Ploywingo//alpha
rm -f "$HOME/.local/bin/ploywingo-folders" \
  "${XDG_DATA_HOME:-$HOME/.local/share}/applications/io.github.c0ffeeoverdose.Ploywingo.Folders.desktop"
```

To delete the entire Wine profile, select **Uninstall LINE…** and check
**Also remove app data** before removing Ploywingo. This permanently deletes
the profile, including `LINE/Data` and the local private key. If installation
did not finish, use **Delete Wine profile…** in the app menu instead.

</details>

---

Ploywingo is an independent project licensed under the [MIT License](LICENSE).
It is unaffiliated with LY Corporation, which distributes LINE separately.
Wine, fonts, and other bundled components retain their own licenses.
