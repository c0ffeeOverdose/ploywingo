# Ploywingo — Linux で LINE を使う

[English](README.md) · [ภาษาไทย](README.th.md) · 日本語 · [繁體中文](README.zh-TW.md)

Ploywingo は、Wine と Flatpak を使って Linux 上で Windows 版 LINE を起動する非公式ランチャーです。

> [!WARNING]
> **試験版です。** Ploywingo は、端末上で生成した証明書を使って Wine の DLL のコピーに署名します。
> 証明書には Microsoft の名前が記載されていますが、Microsoft が発行したものではありません。

## インストールと更新

X11 または XWayland が使える x86_64 Linux 環境に、Flatpak、GNOME Runtime 50、
GTK 4、`desktop-file-utils`、`curl` を用意してください。

[スクリプト](install.sh)を確認し、[Installation](README.md#installation) のコマンドを実行します。
更新にも同じコマンドを使えます。アプリメニューから **Ploywingo** を開き、LINE をインストールします。

初期設定ではフォルダーを共有しません。ファイルを添付するには、LINE と Ploywingo を終了し、
**Ploywingo Folders** でフォルダーを選んでから LINE を再起動します。
この Flatpak 内のすべてのプログラムが共有フォルダーを読み取れます。
**Downloads** を共有すると、ファイルの変更や削除も可能になります。
