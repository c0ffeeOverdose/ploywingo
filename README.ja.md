<h1 align="center">
  <img src="data/icons/ploywingo.svg" width="80" alt=""><br>
  Ploywingo — Linux で LINE を使う
</h1>

<p align="center">Wine と Flatpak を使って Linux 上で Windows 版 LINE を起動できます。<br>
Ploywingo は非公式のランチャーです。</p>

<p align="center">
  <a href="README.md">English</a> · <a href="README.th.md">ภาษาไทย</a> ·
  日本語 · <a href="README.zh-TW.md">繁體中文</a>
</p>

<p align="center">
  <img src="data/first-launch.png" width="440" alt="LINE のインストーラーをダウンロードするか、手元のファイルを開くかを選ぶ Ploywingo の初回起動画面">
</p>

<p align="center">
  <a href="#installation">インストール</a> ·
  <a href="https://github.com/c0ffeeOverdose/ploywingo-line-for-linux/releases">リリース</a> ·
  <a href="https://github.com/c0ffeeOverdose/ploywingo-line-for-linux/issues">不具合の報告</a> ·
  <a href="CONTRIBUTING.md">開発への参加</a>
</p>

> [!WARNING]
> **試験版です。** LINE は Windows ライブラリに Microsoft の署名があるかどうかを確認します。
> Ploywingo は、端末上で生成した証明書を使って専用プロファイル内の Wine の DLL のコピーに署名します。
> 証明書には Microsoft の名前が記載されていますが、Microsoft が発行したものではありません。
> あるテスターが 1 つの Linux デスクトップ環境で、インストール、ログイン、タイ語でのチャット、
> 添付ファイルの選択画面の表示を確認しています。

Ploywingo の Flatpak には Wine と、タイ語、日本語、絵文字のフォントが含まれています。
LINE は他の Windows アプリとは別の専用 Wine プロファイルを使います。
互換性のために使う証明書と秘密鍵はこのプロファイル内に保管され、署名の対象は Wine の DLL のコピーだけです。
LINE や Wine の更新後に修復が必要になることがあります。

<a id="installation"></a>

## インストールと更新

X11 または XWayland が使える x86_64 Linux 環境に、[Flatpak](https://flatpak.org/setup/)、
GNOME 50 ランタイム、GTK 4、`desktop-file-utils`、`curl` をインストールしてください。
公開されている最新版をインストールするには、次のコマンドを実行します。

```sh
curl -fsSL https://raw.githubusercontent.com/c0ffeeOverdose/ploywingo-line-for-linux/main/install.sh | bash
```

スクリプトは最新版をダウンロードし、SHA256 チェックサムを検証してから、
現在のユーザー用に **Ploywingo** と **Ploywingo Folders** をインストールまたは更新します。
次回の更新時も同じコマンドを実行してください。

手動でインストールする場合は、[リリースページ](https://github.com/c0ffeeOverdose/ploywingo-line-for-linux/releases)
から `Ploywingo-linux-x86_64.tar.gz` をダウンロードして展開し、`./Ploywingo/install.sh` を実行します。
フォルダー設定アプリは、選択した権限を Flatpak に反映するため、ホストの Linux 上で直接動作します。
単体の `Ploywingo.flatpak` に含まれるのはランチャーのみです。

## ソースからビルドしてインストールする

x86_64 Linux、Flathub を設定済みの [Flatpak](https://flatpak.org/setup/)、X11 または XWayland が必要です。
一時ファイルと Wine プロファイル用にそれぞれ 1 GiB、それに加えて GNOME ランタイムと SDK 用の空き容量を確保してください。

<details>
<summary><strong>初めてビルドする場合は、ツールと SDK を準備します</strong></summary>

GNU Make、安定版の Cargo、`flatpak-builder`、`ostree`、`pkg-config`、`desktop-file-utils`、
`appstreamcli`、GTK 4.10 以上と libadwaita 1.5 以上の開発用パッケージをインストールし、次のコマンドを実行します。

```sh
flatpak install --system flathub org.gnome.Platform//50
flatpak install --user flathub org.gnome.Sdk//50 org.freedesktop.Sdk.Extension.rust-stable//25.08
```

</details>

プロジェクトのディレクトリで次のコマンドを実行します。

```sh
make flatpak
make install
```

アプリメニューから **Ploywingo** を開きます。LINE からインストーラーをダウンロードするには **Install LINE**、
手元の `LineInst.exe` を使うには **Choose local file…** を選びます。
どちらの場合も、インストーラーの署名を検証するためにインターネット接続が必要です。

## LINE のウィンドウを再表示する

**×** でウィンドウを閉じた後も LINE が動作している場合は、システムトレイの Ploywingo アイコンをクリックします。
右クリックすると **Show LINE**、**Open Ploywingo**、**Quit…** を選べます。
アイコンを表示するには、StatusNotifierItem に対応したトレイが必要です。

トレイがない場合は、Ploywingo で **Show LINE** を選ぶか、アプリメニューから Ploywingo をもう一度開いてください。
**Hide launcher** を選ぶと、LINE を起動したままランチャーだけを非表示にできます。

## LINE とフォルダーを共有する

初期設定ではフォルダーを共有しません。

1. LINE と Ploywingo を終了し、アプリメニューから **Ploywingo Folders** を開きます。
2. フォルダーを選んで **Save** をクリックします。この Flatpak 内のすべてのプログラムが、選んだフォルダーの中身を読み取れるようになります。
   **Downloads** を共有すると、その中のファイルの変更や削除も可能になります。
3. LINE をもう一度開き、添付ファイルの選択画面のサイドバーで **Linux** または **Downloads** を選びます。
   ショートカットをカスタマイズしている場合は、`C:\Linux` を直接開いてください。
   Linux 側にファイルを保存するには、**Save As** で `C:\Linux\Downloads` を選びます。

共有を解除するには、対象のチェックを外して設定を保存します。既存のファイルは元の場所に残ります。
設定アプリが管理するのは、ユーザーごとの Flatpak の権限設定です。
別の方法でアクセスを許可している場合は、共有を解除してもアクセスできることがあります。

## 不具合を報告する

LINE が応答しなくなったら、Ploywingo を開いて、まず **Close LINE** を試してください。
**Force quit…** を使うと未送信のメッセージが失われることがあります。
それでも終了できない場合は、ファイル選択画面が表示されたか、その画面を閉じられたかもお知らせください。

**Menu → Diagnostics** を開き、Flatpak のビルド、Linux ディストリビューション、
デスクトップ環境、最後に成功した操作を添えて[不具合を報告してください](https://github.com/c0ffeeOverdose/ploywingo-line-for-linux/issues/new/choose)。
ログインコード、QR コード、トーク履歴は含めないでください。

LINE が DLL について `NO_SIGNATURE` または `INVALID_SIGNATURE` を表示した場合は、
**Repair LINE…** を選んでプロファイル内の Wine ライブラリに再署名します。

<details>
<summary>Ploywingo のアンインストールと LINE データの削除</summary>

データを残してランチャーだけを削除する場合は、まず **Ploywingo Folders** ですべてのフォルダーの共有を解除し、
次のコマンドを実行します。

```sh
flatpak uninstall --user io.github.c0ffeeoverdose.Ploywingo//alpha
rm -f "$HOME/.local/bin/ploywingo-folders" \
  "${XDG_DATA_HOME:-$HOME/.local/share}/applications/io.github.c0ffeeoverdose.Ploywingo.Folders.desktop"
```

Wine プロファイル全体を削除する場合は、Ploywingo をアンインストールする前に **Uninstall LINE…** を選び、
**Also remove app data** にチェックを入れてください。
`LINE/Data` と端末上の秘密鍵を含むプロファイル全体が完全に削除され、元に戻せません。
インストールが完了していない場合は、代わりにアプリメニューから **Delete Wine profile…** を選びます。

</details>

---

Ploywingo は [MIT ライセンス](LICENSE)で公開している独立したプロジェクトです。
LINE は LINEヤフー株式会社（LY Corporation）が別途配布しており、本プロジェクトは同社とは関係ありません。
Wine、フォント、その他の同梱コンポーネントには、それぞれのライセンスが適用されます。
