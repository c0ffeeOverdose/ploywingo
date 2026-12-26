<h1 align="center">
  <img src="data/icons/ploywingo.svg" width="80" alt=""><br>
  Ploywingo — 在 Linux 上使用 LINE 電腦版
</h1>

<p align="center">透過 Wine 和 Flatpak 在 Linux 上執行 Windows 版 LINE。<br>
Ploywingo 是非官方的 LINE 啟動器。</p>

<p align="center">
  <a href="README.md">English</a> · <a href="README.th.md">ภาษาไทย</a> ·
  <a href="README.ja.md">日本語</a> · 繁體中文
</p>

<p align="center">
  <img src="data/first-launch.png" width="440" alt="Ploywingo 首次啟動時，可選擇下載 LINE 安裝程式或開啟本機檔案">
</p>

<p align="center">
  <a href="#installation">安裝方式</a> ·
  <a href="https://github.com/c0ffeeOverdose/ploywingo-line-for-linux/releases">版本下載</a> ·
  <a href="https://github.com/c0ffeeOverdose/ploywingo-line-for-linux/issues">問題回報</a> ·
  <a href="CONTRIBUTING.md">參與開發</a>
</p>

> [!WARNING]
> **實驗版本。** LINE 會檢查 Windows 程式庫是否有 Microsoft 的數位簽章。
> Ploywingo 使用在本機產生的憑證，為專用設定檔中的 Wine DLL 副本簽章。
> 這張憑證使用 Microsoft 的名稱，但並非由 Microsoft 核發。
> 一名測試者已在一套 Linux 桌面環境中確認可以安裝、登入、以泰文聊天及開啟附件選擇視窗。

Ploywingo 的 Flatpak 套件包含 Wine，以及泰文、日文和表情符號字型。
LINE 使用獨立的 Wine 設定檔，與其他 Windows 應用程式分開。
相容性憑證和私密金鑰都保存在這個設定檔中，且只有 Wine 的 DLL 副本會經過簽章。
更新 LINE 或 Wine 後，可能需要執行修復。

<a id="installation"></a>

## 安裝與更新

請使用支援 X11 或 XWayland 的 x86_64 Linux 系統，並先安裝 [Flatpak](https://flatpak.org/setup/)、
GNOME 50 執行環境、GTK 4、`desktop-file-utils` 和 `curl`。執行下列指令即可安裝最新發布的版本：

```sh
curl -fsSL https://raw.githubusercontent.com/c0ffeeOverdose/ploywingo-line-for-linux/main/install.sh | bash
```

指令稿會下載最新版本、核對 SHA256 檢查碼，然後為目前的使用者安裝或更新 **Ploywingo** 和 **Ploywingo Folders**。
日後要更新時，請再次執行同一條指令。

若要手動安裝，請從[版本下載頁面](https://github.com/c0ffeeOverdose/ploywingo-line-for-linux/releases)
下載 `Ploywingo-linux-x86_64.tar.gz`，解壓縮後執行 `./Ploywingo/install.sh`。
資料夾設定工具直接在 Linux 主機上執行，以便依照你的選擇調整 Flatpak 權限。
單獨下載的 `Ploywingo.flatpak` 只包含啟動器。

## 從原始碼建置並安裝

你需要 x86_64 Linux、已設定 Flathub 的 [Flatpak](https://flatpak.org/setup/)，以及 X11 或 XWayland。
請為暫存檔和 Wine 設定檔各預留 1 GiB，並另外預留安裝 GNOME 執行環境和 SDK 所需的空間。

<details>
<summary><strong>第一次建置？請先準備工具和 SDK</strong></summary>

請安裝 GNU Make、穩定版 Cargo、`flatpak-builder`、`ostree`、`pkg-config`、`desktop-file-utils`、
`appstreamcli`，以及 GTK 4.10 以上和 libadwaita 1.5 以上版本的開發套件，然後執行：

```sh
flatpak install --system flathub org.gnome.Platform//50
flatpak install --user flathub org.gnome.Sdk//50 org.freedesktop.Sdk.Extension.rust-stable//25.08
```

</details>

在專案目錄中執行：

```sh
make flatpak
make install
```

從應用程式選單開啟 **Ploywingo**。選擇 **Install LINE** 可從 LINE 下載安裝程式，
或選擇 **Choose local file…** 使用本機的 `LineInst.exe`。
兩種方式都需要連上網際網路，才能驗證安裝程式的數位簽章。

## 重新顯示 LINE 視窗

如果按下 **×** 關閉視窗後，LINE 仍在背景執行，請點選系統匣中的 Ploywingo 圖示。
在圖示上按右鍵，可選擇 **Show LINE**、**Open Ploywingo** 或 **Quit…**。
系統匣必須支援 StatusNotifierItem 才能顯示圖示。

如果沒有系統匣，請在 Ploywingo 中選擇 **Show LINE**，或從應用程式選單再次開啟 Ploywingo。
選擇 **Hide launcher** 只會隱藏啟動器，LINE 會繼續執行。

## 與 LINE 共用資料夾

預設不共用任何資料夾。

1. 結束 LINE 和 Ploywingo，然後從應用程式選單開啟 **Ploywingo Folders**。
2. 勾選資料夾並按下 **Save**。這個 Flatpak 內的所有程式都能讀取所選資料夾中的檔案。
   如果勾選 **Downloads**，這些程式還能修改及刪除其中的檔案。
3. 再次開啟 LINE，在附件選擇視窗的側邊欄選擇 **Linux** 或 **Downloads**。
   如果你曾自訂捷徑，請直接開啟 `C:\Linux`。
   若要將檔案儲存到 Linux，請在 **Save As** 視窗中選擇 `C:\Linux\Downloads`。

若要停止共用，請取消勾選該資料夾並儲存設定。原有檔案會留在原處。
設定工具只管理目前使用者的 Flatpak 權限覆寫設定。
如果你曾透過其他方式授予存取權，程式仍可能透過那些權限存取資料夾。

## 回報問題

如果 LINE 沒有回應，請開啟 Ploywingo，先試試 **Close LINE**。
使用 **Force quit…** 可能會遺失尚未送出的訊息。
如果仍然無法結束 LINE，回報時請說明是否曾出現檔案選擇視窗，以及能否關閉該視窗。

開啟 **Menu → Diagnostics**，然後[回報問題](https://github.com/c0ffeeOverdose/ploywingo-line-for-linux/issues/new/choose)。
請提供 Flatpak 建置版本、Linux 發行版、桌面環境，以及最後一個成功完成的步驟。
請勿附上登入驗證碼、QR Code 或聊天記錄。

如果 LINE 顯示某個 DLL 的錯誤代碼為 `NO_SIGNATURE` 或 `INVALID_SIGNATURE`，
請選擇 **Repair LINE…**，為設定檔中的 Wine 程式庫重新簽章。

<details>
<summary>解除安裝 Ploywingo 或刪除 LINE 資料</summary>

若要移除啟動器並保留資料，請先在 **Ploywingo Folders** 中取消所有資料夾的共用權限，然後執行：

```sh
flatpak uninstall --user io.github.c0ffeeoverdose.Ploywingo//alpha
rm -f "$HOME/.local/bin/ploywingo-folders" \
  "${XDG_DATA_HOME:-$HOME/.local/share}/applications/io.github.c0ffeeoverdose.Ploywingo.Folders.desktop"
```

若要刪除整個 Wine 設定檔，請在移除 Ploywingo 前選擇 **Uninstall LINE…**，並勾選 **Also remove app data**。
這會永久刪除整個設定檔，包括 `LINE/Data` 和本機私密金鑰。
如果安裝尚未完成，請改從應用程式選單選擇 **Delete Wine profile…**。

</details>

---

Ploywingo 是採用 [MIT 授權條款](LICENSE) 的獨立專案，與另行發行 LINE 的 LY Corporation 無關。
Wine、字型及其他隨附元件仍適用各自的授權條款。
