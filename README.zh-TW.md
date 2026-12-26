# Ploywingo — 在 Linux 上安裝 LINE 電腦版

[English](README.md) · [ภาษาไทย](README.th.md) · [日本語](README.ja.md) · 繁體中文

Ploywingo 是非官方啟動器，透過 Wine 和 Flatpak 在 Linux 上執行 Windows 版 LINE。

> [!WARNING]
> **實驗版本。** Ploywingo 使用在本機產生的憑證為 Wine 的 DLL 副本簽章。
> 這張憑證使用 Microsoft 的名稱，但並非由 Microsoft 核發。

## 安裝與更新

請使用支援 X11 或 XWayland 的 x86_64 Linux 系統，並先安裝 Flatpak、GNOME Runtime 50、
GTK 4、`desktop-file-utils` 和 `curl`。

請先檢閱[安裝指令稿](install.sh)，再執行 [Installation](README.md#installation) 中的指令。
日後可用同一條指令更新。安裝完成後，從應用程式選單開啟 **Ploywingo**，再安裝 LINE。

預設不分享任何資料夾。若要傳送附件，請先關閉 LINE 和 Ploywingo，
在 **Ploywingo Folders** 選取資料夾後，再開啟 LINE。
此 Flatpak 內的所有程式都能讀取共用資料夾。若分享 **Downloads**，程式還能修改及刪除其中的檔案。
