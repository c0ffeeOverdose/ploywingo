# Ploywingo — วิธีติดตั้ง LINE บน Linux

[English](README.md) · ภาษาไทย · [日本語](README.ja.md) · [繁體中文](README.zh-TW.md)

Ploywingo เป็นตัวเปิด LINE เวอร์ชัน Windows บน Linux ผ่าน Wine และ Flatpak
เป็นโครงการอิสระ ไม่ใช่แอปทางการของ LINE

> [!WARNING]
> **รุ่นทดลอง** Ploywingo ลงนามในสำเนา DLL ของ Wine ด้วยใบรับรองที่สร้างในเครื่อง
> ใบรับรองนี้ใช้ชื่อ Microsoft แต่ Microsoft ไม่ได้เป็นผู้ออกให้

## ติดตั้งและอัปเดต

ใช้ Linux x86_64 ที่มี X11 หรือ XWayland และติดตั้ง Flatpak, GNOME Runtime 50,
GTK 4, `desktop-file-utils` และ `curl` ก่อน

[อ่านสคริปต์](install.sh) ก่อนรันคำสั่งในหัวข้อ [Installation](README.md#installation)
คำสั่งเดียวกันใช้ได้ทั้งติดตั้งและอัปเดต จากนั้นเปิด **Ploywingo** จากเมนูแอปเพื่อติดตั้ง LINE

ระบบไม่แชร์โฟลเดอร์โดยอัตโนมัติ หากต้องการแนบไฟล์ ให้ปิด LINE และ Ploywingo
แล้วเลือกโฟลเดอร์ใน **Ploywingo Folders** ก่อนเปิด LINE อีกครั้ง
ทุกโปรแกรมใน Flatpak นี้อ่านโฟลเดอร์ที่เลือกได้ และแก้ไขหรือลบไฟล์ใน **Downloads** ได้ด้วยหากเปิดสิทธิ์
