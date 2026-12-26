<h1 align="center">
  <img src="data/icons/ploywingo.svg" width="80" alt=""><br>
  Ploywingo — ใช้ LINE บน Linux
</h1>

<p align="center">ใช้ LINE เวอร์ชัน Windows บน Linux ผ่าน Wine และ Flatpak<br>
Ploywingo เป็นตัวเปิดแอปที่พัฒนาโดยอิสระ ไม่ใช่ผลิตภัณฑ์ทางการของ LINE</p>

<p align="center">
  <a href="README.md">English</a> · ภาษาไทย ·
  <a href="README.ja.md">日本語</a> · <a href="README.zh-TW.md">繁體中文</a>
</p>

<p align="center">
  <img src="data/first-launch.png" width="440" alt="หน้าจอ Ploywingo ให้เลือกดาวน์โหลดตัวติดตั้ง LINE หรือเปิดไฟล์ที่มีอยู่ในเครื่อง">
</p>

<p align="center">
  <a href="#installation">วิธีติดตั้ง</a> ·
  <a href="https://github.com/c0ffeeOverdose/ploywingo-line-for-linux/releases">ดาวน์โหลด</a> ·
  <a href="https://github.com/c0ffeeOverdose/ploywingo-line-for-linux/issues">แจ้งปัญหา</a> ·
  <a href="CONTRIBUTING.md">ร่วมพัฒนา</a>
</p>

> [!WARNING]
> **รุ่นทดลอง** LINE ตรวจว่าไลบรารีของ Windows มีลายเซ็นของ Microsoft หรือไม่
> Ploywingo ลงนามในสำเนาไฟล์ DLL ของ Wine ภายในโปรไฟล์เฉพาะด้วยใบรับรองที่สร้างในเครื่อง
> ใบรับรองนี้ใช้ชื่อ Microsoft แต่ Microsoft ไม่ได้เป็นผู้ออกให้
> ผู้ทดสอบหนึ่งรายยืนยันว่าติดตั้ง เข้าสู่ระบบ แชตภาษาไทย และเปิดหน้าต่างเลือกไฟล์แนบได้
> บนเดสก์ท็อป Linux ที่ใช้ทดสอบหนึ่งเครื่อง

แพ็กเกจ Flatpak ของ Ploywingo มี Wine พร้อมฟอนต์ภาษาไทย ภาษาญี่ปุ่น และอีโมจิ
LINE ใช้โปรไฟล์ Wine ของตัวเอง แยกจากแอป Windows อื่น ๆ ในเครื่อง
ใบรับรองและกุญแจส่วนตัวจะอยู่ในโปรไฟล์นี้ และ Ploywingo จะลงนามเฉพาะสำเนา DLL ของ Wine เท่านั้น
หลังอัปเดต LINE หรือ Wine คุณอาจต้องใช้คำสั่ง **Repair LINE…**

<a id="installation"></a>

## วิธีติดตั้งและอัปเดต

ใช้ Linux x86_64 ที่มี X11 หรือ XWayland และติดตั้ง [Flatpak](https://flatpak.org/setup/),
รันไทม์ GNOME 50, GTK 4, `desktop-file-utils` และ `curl` ก่อน
จากนั้นรันคำสั่งนี้เพื่อติดตั้งรุ่นล่าสุดที่เผยแพร่แล้ว

```sh
curl -fsSL https://raw.githubusercontent.com/c0ffeeOverdose/ploywingo-line-for-linux/main/install.sh | bash
```

สคริปต์จะดาวน์โหลดแพ็กเกจ ตรวจสอบค่า SHA256 แล้วติดตั้งหรืออัปเดต **Ploywingo**
และ **Ploywingo Folders** เฉพาะบัญชีผู้ใช้ของคุณ เมื่อต้องการอัปเดต ให้รันคำสั่งเดิมอีกครั้ง

หากต้องการดาวน์โหลดเอง ให้เลือก `Ploywingo-linux-x86_64.tar.gz` จากหน้า
[Releases](https://github.com/c0ffeeOverdose/ploywingo-line-for-linux/releases)
แตกไฟล์แล้วรัน `./Ploywingo/install.sh` แอปตั้งค่าโฟลเดอร์ทำงานบน Linux โดยตรง
เพื่อปรับสิทธิ์ของ Flatpak ตามที่คุณเลือก ส่วนไฟล์ `Ploywingo.flatpak` ที่แยกให้ดาวน์โหลดมีเฉพาะตัวเปิดแอป

## บิลด์และติดตั้งจากซอร์ส

ใช้ Linux x86_64 ที่มี X11 หรือ XWayland และ [Flatpak](https://flatpak.org/setup/) ที่ตั้งค่า Flathub แล้ว
เตรียมพื้นที่สำหรับไฟล์ชั่วคราวและโปรไฟล์ Wine อย่างละ 1 GiB
รวมทั้งพื้นที่เพิ่มเติมสำหรับรันไทม์และ SDK ของ GNOME

<details>
<summary><strong>บิลด์ครั้งแรก? เตรียมเครื่องมือและ SDK</strong></summary>

ติดตั้ง GNU Make, Cargo รุ่นเสถียร, `flatpak-builder`, `ostree`, `pkg-config`,
`desktop-file-utils`, `appstreamcli` และแพ็กเกจสำหรับพัฒนา GTK 4.10 ขึ้นไป
กับ libadwaita 1.5 ขึ้นไป จากนั้นรัน

```sh
flatpak install --system flathub org.gnome.Platform//50
flatpak install --user flathub org.gnome.Sdk//50 org.freedesktop.Sdk.Extension.rust-stable//25.08
```

</details>

รันคำสั่งต่อไปนี้ในโฟลเดอร์โปรเจกต์

```sh
make flatpak
make install
```

เปิด **Ploywingo** จากเมนูแอป เลือก **Install LINE** เพื่อดาวน์โหลดตัวติดตั้งจาก LINE
หรือ **Choose local file…** เพื่อใช้ไฟล์ `LineInst.exe` ที่มีอยู่ในเครื่อง
ทั้งสองวิธีต้องเชื่อมต่ออินเทอร์เน็ตเพื่อตรวจสอบลายเซ็นของตัวติดตั้ง

## เรียกหน้าต่าง LINE กลับมา

หากกด **×** แล้ว LINE ยังทำงานอยู่เบื้องหลัง ให้คลิกไอคอน Ploywingo ในถาดระบบ
หรือคลิกขวาเพื่อเลือก **Show LINE**, **Open Ploywingo** หรือ **Quit…**
เดสก์ท็อปต้องมีตัวแสดงไอคอนที่รองรับ StatusNotifierItem

หากไม่มีถาดระบบ ให้เลือก **Show LINE** ใน Ploywingo หรือเปิด Ploywingo อีกครั้งจากเมนูแอป
ปุ่ม **Hide launcher** จะซ่อนเฉพาะตัวเปิดแอป โดย LINE ยังทำงานต่อ

## แชร์โฟลเดอร์กับ LINE

ค่าเริ่มต้นคือไม่แชร์โฟลเดอร์ใด ๆ

1. ปิด LINE และ Ploywingo แล้วเปิด **Ploywingo Folders** จากเมนูแอป
2. เลือกโฟลเดอร์แล้วกด **Save** ทุกโปรแกรมใน Flatpak นี้จะอ่านไฟล์ในโฟลเดอร์ที่เลือกได้
   หากเลือก **Downloads** โปรแกรมเหล่านี้จะแก้ไขและลบไฟล์ในนั้นได้ด้วย
3. เปิด LINE อีกครั้ง ในหน้าต่างเลือกไฟล์แนบ ให้เลือก **Linux** หรือ **Downloads** จากแถบด้านข้าง
   หากเคยปรับแต่งทางลัด ให้เปิด `C:\Linux` โดยตรง
   หากต้องการบันทึกไฟล์ลงเครื่อง Linux ให้เลือก `C:\Linux\Downloads` ในหน้าต่าง **Save As**

หากต้องการหยุดแชร์ ให้เอาเครื่องหมายถูกหน้าโฟลเดอร์ออกแล้วบันทึก ไฟล์เดิมจะยังอยู่ที่เดิม
แอปตั้งค่านี้จัดการสิทธิ์ Flatpak เฉพาะบัญชีผู้ใช้ของคุณ
หากให้สิทธิ์ไว้แยกต่างหาก โปรแกรมอาจยังเข้าถึงโฟลเดอร์ได้ผ่านสิทธิ์นั้น

## แจ้งปัญหา

หาก LINE ค้าง ให้เปิด Ploywingo แล้วลองเลือก **Close LINE** ก่อน
การใช้ **Force quit…** อาจทำให้ข้อความที่ยังไม่ได้ส่งหายไป
หากยังปิดไม่ได้ โปรดระบุด้วยว่ามีหน้าต่างเลือกไฟล์ปรากฏขึ้นหรือไม่ และปิดหน้าต่างนั้นได้หรือเปล่า

เปิด **Menu → Diagnostics** แล้ว[ส่งรายงานปัญหา](https://github.com/c0ffeeOverdose/ploywingo-line-for-linux/issues/new/choose)
ระบุบิลด์ Flatpak, ดิสโทร Linux, เดสก์ท็อปที่ใช้ และขั้นตอนสุดท้ายที่ทำสำเร็จ
อย่าแนบรหัสเข้าสู่ระบบ คิวอาร์โค้ด หรือประวัติแชต

หาก LINE แจ้ง `NO_SIGNATURE` หรือ `INVALID_SIGNATURE` สำหรับไฟล์ DLL
ให้เลือก **Repair LINE…** เพื่อลงนามในไลบรารี Wine ภายในโปรไฟล์อีกครั้ง

<details>
<summary>ถอนการติดตั้ง Ploywingo หรือลบข้อมูล LINE</summary>

หากต้องการถอนการติดตั้งตัวเปิดแอปแต่เก็บข้อมูลไว้ ให้ยกเลิกสิทธิ์โฟลเดอร์ทั้งหมดใน
**Ploywingo Folders** ก่อน แล้วรัน

```sh
flatpak uninstall --user io.github.c0ffeeoverdose.Ploywingo//alpha
rm -f "$HOME/.local/bin/ploywingo-folders" \
  "${XDG_DATA_HOME:-$HOME/.local/share}/applications/io.github.c0ffeeoverdose.Ploywingo.Folders.desktop"
```

หากต้องการลบโปรไฟล์ Wine ทั้งหมด ให้เลือก **Uninstall LINE…** แล้วทำเครื่องหมายที่
**Also remove app data** ก่อนถอนการติดตั้ง Ploywingo
การดำเนินการนี้จะลบโปรไฟล์อย่างถาวร รวมถึง `LINE/Data` และกุญแจส่วนตัวในเครื่อง
หากติดตั้งไม่สำเร็จ ให้เลือก **Delete Wine profile…** จากเมนูแอปแทน

</details>

---

Ploywingo เป็นโครงการอิสระภายใต้[สัญญาอนุญาต MIT](LICENSE)
ไม่มีส่วนเกี่ยวข้องกับ LY Corporation ซึ่งเป็นผู้จัดจำหน่าย LINE แยกต่างหาก
Wine ฟอนต์ และส่วนประกอบอื่นที่มาพร้อมแพ็กเกจยังอยู่ภายใต้สัญญาอนุญาตของแต่ละโครงการ
