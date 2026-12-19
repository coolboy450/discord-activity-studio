# Discord Activity Studio

แอปเดสก์ท็อป Windows สำหรับสร้าง แก้ไข บันทึก และเปิดใช้ **Discord Rich Presence** แบบกำหนดเอง
เขียนด้วย Rust + egui/eframe ทำงานผ่าน **Discord local IPC** เท่านั้น

> แอปนี้ **ไม่เคยขอ อ่าน เก็บ หรือส่ง token ของบัญชี Discord** ไม่ใช่ self-bot ไม่ควบคุมหน้าต่าง Discord
> และไม่ส่งข้อมูลไปเซิร์ฟเวอร์ใด ๆ สิ่งที่ส่งให้ Discord บนเครื่องตัวเองมีแค่ Application ID กับข้อมูลกิจกรรม

![ตัวแก้ไขโปรไฟล์](docs/screenshots/editor.png)

*ภาพจับจากการรันบน Linux (Xvfb) ระหว่างพัฒนา หน้าตาบน Windows ควรใกล้เคียงกัน ยกเว้นฟอนต์*

## ความสามารถ

- **โปรไฟล์กิจกรรม**: สร้าง ทำสำเนา ลบ (มีหน้าต่างยืนยัน) เปลี่ยนชื่อ เลื่อนลำดับ เลือก เปิด/ปิดใช้งาน
- แต่ละโปรไฟล์มี: ประเภท (Playing / Listening / Watching / Competing), Activity name, Details, State,
  Large/Small image key + tooltip, เวลาที่ผ่านไป (เปิด/ปิดได้), ปุ่มสูงสุด 2 ปุ่ม (ข้อความ + URL `https://`)
- **โปรไฟล์ตัวอย่าง** 17 แบบที่แก้หรือลบได้ทั้งหมด: นอน, ทำงาน, เล่นเกม, เขียนโค้ด, Claude กำลังวางแผน, Codex กำลังลงมือทำ
  และ **ชุดโปรไฟล์ dev** 11 แบบ (VS Code, JetBrains IDE, Visual Studio, Terminal, Git, Docker, ฐานข้อมูล, ทดสอบ API,
  พัฒนาเกม, เอกสาร / โน้ต, คุยกับ AI) ผู้ใช้เดิมกด **⚡ อัตโนมัติ → เพิ่มชุดโปรไฟล์ dev** เพื่อเพิ่มภายหลัง (ไม่ทับของเดิม)
- **สลับโปรไฟล์อัตโนมัติตามแอปที่เปิด** (ปุ่ม ⚡ อัตโนมัติ): เปิด VS Code → โปรไฟล์ VS Code ขึ้นเอง ปิดแอป → กลับไปโปรไฟล์ที่คุณ
  Apply เอง (หรือ Clear) กฎเรียงลำดับ ตัวบนชนะ ใส่หลายชื่อโปรเซสคั่นด้วย `|` และใช้ `*` ได้ **ปิดไว้เป็นค่าเริ่มต้น**
  แอปอ่านเฉพาะชื่อโปรเซสในเครื่องเพื่อเทียบกับกฎ ไม่บันทึกและไม่ส่งออกไปไหน
- **แยกสถานะตามบัญชี Discord**: เปิด Discord หลายบัญชี (หลาย client) แล้วเลือกใน ⚙ ตั้งค่า ว่าแต่ละบัญชีจะ
  ตามโปรไฟล์ที่ Apply / ตรึงโปรไฟล์ของตัวเอง / ไม่แสดงอะไร (ใช้ข้อมูลบัญชีจาก Discord IPC ในเครื่องเท่านั้น ไม่ใช้ token)
- **Preview**: การ์ดจำลองที่อัปเดตทันที มีป้าย PREVIEW และข้อความว่า "ไม่ใช่โปรไฟล์ Discord จริง"
- **ตรวจข้อมูลก่อนส่ง**: ความยาวข้อความตามกฎของ Discord, Application ID 17–20 หลัก, URL ต้องเป็น `https://`
  ช่องที่ผิดแสดงเป็นสีแดงพร้อมเหตุผล และปุ่ม Apply จะถูกปิดพร้อมบอกสาเหตุ
- **System tray** (Windows): แสดง/ซ่อนหน้าต่าง, เลือกโปรไฟล์แล้ว Apply, Apply โปรไฟล์ที่เลือก, Clear Activity,
  เปิด/ปิด Start with Windows, ออกจากโปรแกรม (คลิกซ้ายที่ไอคอน = แสดง/ซ่อน)
- **หลาย Discord พร้อมกัน**: ส่งสถานะไปทุก Discord ที่เปิดอยู่ (ค่าเริ่มต้น) หรือเลือกเฉพาะตัวแรกได้ในตั้งค่า
- **ตั้งค่า**: Discord Application ID, เปิดพร้อม Windows, Apply โปรไฟล์ล่าสุดตอนเปิด, ย่อไป tray เมื่อกดปิด,
  ภาษาไทย/English, สีธีม (6 สีสำเร็จรูป + เลือกเอง)
- **บันทึกอัตโนมัติ** 0.6 วินาทีหลังแก้ไข แบบ atomic (ไม่ทำให้ไฟล์เสียแม้ปิดกลางคัน) ดู [docs/CONFIGURATION.md](docs/CONFIGURATION.md)
- **Status bar**: สถานะการบันทึก, สถานะ IPC, ข้อผิดพลาดล่าสุด (ปิดได้), เวลาอัปเดตล่าสุด
- คีย์ลัด: `Ctrl+Enter` = Apply, `Ctrl+N` = โปรไฟล์ใหม่

## เริ่มใช้งาน

1. สร้าง Discord Application และคัดลอก **Application ID** ตาม [docs/DISCORD_SETUP.md](docs/DISCORD_SETUP.md)
2. เปิด **Discord Desktop** ไว้
3. เปิด `discord-activity-studio.exe` → **ตั้งค่า** → วาง Application ID
4. เลือกโปรไฟล์ → **Apply**

ถ้า Discord ไม่ได้เปิดอยู่ แอปจะแสดง "ไม่พบ Discord Desktop" ที่แถบด้านบนและ status bar โดยไม่ปิดตัวเอง
เปิด Discord แล้วกด **เชื่อมต่อ** หรือ **Apply** ใหม่ได้เลย

![สถานะเมื่อ Discord ไม่ได้เปิด](docs/screenshots/discord-not-running.png)

## Build จาก source

ต้องมี Rust 1.88 ขึ้นไป (พัฒนาด้วย 1.97)

บน Windows (MSVC หรือ GNU toolchain):

```bash
cargo build --release
```

ไฟล์ที่ได้: `target\release\discord-activity-studio.exe`

Cross-compile จาก Linux (วิธีที่ใช้สร้างไฟล์ release ของ repo นี้):

```bash
rustup target add x86_64-pc-windows-gnu
```

```bash
sudo apt-get install -y mingw-w64
```

```bash
cargo build --release --target x86_64-pc-windows-gnu
```

ไฟล์ที่ได้: `target/x86_64-pc-windows-gnu/release/discord-activity-studio.exe`

## ทดสอบ

```bash
cargo fmt --check
```

```bash
cargo clippy --all-targets --all-features -- -D warnings
```

```bash
cargo test
```

เทสต์ทั้งหมดใช้ fake ของ Discord (stream ที่เขียนสคริปต์ไว้ และ Unix socket pair) จึงรันได้โดยไม่ต้องมี Discord
ครอบคลุม: CRUD โปรไฟล์, load/save JSON, กู้ไฟล์ config เสีย, migration จาก v1, validation (Application ID / ฟิลด์ / URL),
timestamp เปิด/ปิด, ปุ่มสูงสุด 2, การเลือกโปรไฟล์และ clear state, กรณี Discord ไม่ได้เปิด/การเชื่อมต่อขาด

## โครงสร้าง

ดู [docs/IMPLEMENTATION_PLAN.md](docs/IMPLEMENTATION_PLAN.md) สำหรับสถาปัตยกรรม เวอร์ชัน crate และเหตุผลที่เลือก

## ข้อจำกัดที่ทราบ

- **ผ่านการทดสอบอัตโนมัติและบน Linux เท่านั้นเป็นหลัก**: ไฟล์ `.exe` ถูก cross-compile บน Linux (ตรวจด้วย
  `cargo clippy --target x86_64-pc-windows-gnu`) ผู้พัฒนาไม่สามารถรันบน Windows/Discord จริงในสภาพแวดล้อมนี้ ส่วนที่เจ้าของเครื่อง
  ยืนยันบน Windows จริงแล้วคือการตั้งสถานะผ่าน Discord (รวมหลาย client) ส่วน **การสลับอัตโนมัติตามแอป** และ **การแยกบัญชี**
  (ซึ่งอ่านข้อมูลบัญชีจาก READY ของ Discord) ยังไม่เคยเห็นผลบน Discord จริง UI ถูกรันและจับภาพหน้าจอบน Linux (Xvfb) แล้ว
- ชื่อโปรเซสบน Windows เทียบกับชื่อไฟล์ เช่น `Code.exe` (ตรวจกฎจาก “จากแอปที่เปิดอยู่” ได้) แอปที่รันด้วยสิทธิ์สูงกว่าอาจอ่านชื่อไม่ได้
- Discord มักแสดง **ชื่อ Application** จาก Developer Portal แทนช่อง Activity name
- ปุ่มจะเห็นได้เฉพาะคนอื่น ตัวเองจะไม่เห็นบนโปรไฟล์
- Preview เป็นการ์ดจำลอง ไม่ดึงรูปจริง (เพื่อไม่ให้แอปเชื่อมต่ออินเทอร์เน็ต) จะแสดงกรอบ "IMG" แทน
- ถ้า Discord ถูกปิดหลัง Apply แอปจะรู้ตอนส่งคำสั่งครั้งถัดไป (ไม่มีการ poll เบื้องหลัง) และจะเชื่อมต่อใหม่อัตโนมัติ 1 ครั้ง
- System tray และ Start with Windows มีเฉพาะบน Windows; บนระบบอื่นตัวเลือกจะถูกปิดไว้
- ไฟล์ `.exe` ยังไม่มีไอคอนฝังในตัวไฟล์ (ไอคอนหน้าต่างและ tray วาดจากโค้ดตอนรัน) และไม่ได้ code-sign
  Windows SmartScreen อาจเตือนตอนเปิดครั้งแรก
- นับความยาวข้อความเป็นจำนวนตัวอักษร Unicode (สระ/วรรณยุกต์ไทยนับเป็น 1 ตัวต่อเครื่องหมาย)
- ภาษาไทยใช้ฟอนต์ที่มากับ Windows (Leelawadee UI / Tahoma) ไม่ได้แนบฟอนต์มาในโปรแกรม

## ถอนการติดตั้ง / Rollback

แอปเป็นไฟล์ `.exe` เดียว ไม่มีตัวติดตั้ง

1. ปิด Start with Windows ในหน้าตั้งค่า (หรือลบค่า `DiscordActivityStudio` ใน
   `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`)
2. เลือก **ออกจากโปรแกรม** จาก tray
3. ลบไฟล์ `.exe`
4. (ถ้าต้องการ) ลบ `%APPDATA%\DiscordActivityStudio` และ `%LOCALAPPDATA%\DiscordActivityStudio`

ย้อนกลับไปใช้ config ก่อนหน้า: ปิดแอป แล้วคัดลอก `config.json.bak` ทับ `config.json`
ย้อนกลับเวอร์ชันโค้ด: `git log` แล้ว `git checkout <commit>` ก่อน build ใหม่

## License

MIT ดู [LICENSE](LICENSE) และรายการซอฟต์แวร์บุคคลที่สามใน [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md)

Discord เป็นเครื่องหมายการค้าของ Discord Inc. โปรเจกต์นี้ไม่มีส่วนเกี่ยวข้องหรือได้รับการรับรองจาก Discord Inc.

## Now playing (Spotify and other players)

Tick **Use the song playing now** on a profile (the "Listening to Spotify" preset does this for you) and use these
placeholders in details/state/tooltips/image key: `{title}`, `{artist}`, `{album}`, `{cover}`, `{lyric}`.
The song is read **locally** from Windows' media controls (SMTC) — no Spotify login, no token. Discord then shows a
progress bar. Updates are throttled to once every 6 s (Discord rate limit).

Two **opt-in** online lookups (both off by default, switch them in the ♪ window):

- album cover: sends `artist + title` to `itunes.apple.com`
- synced lyrics: sends `artist, title, album, length` to `lrclib.net`

Nothing else leaves your PC. Lyrics can be read in the ♪ window; `{lyric}` puts the current line on your card.
Reading songs only works on Windows.

## Updating

Settings → **Updates**:

- **Check GitHub for updates** (manual, never automatic) asks `api.github.com` for the latest *public* release of
  the configured repository, downloads its `.exe` asset into the `update` folder and offers **Install and restart**.
  Only `https` downloads from github.com / githubusercontent.com are accepted. A private repository (or no release)
  answers "not found".
- **By file**: put a newer `discord-activity-studio.exe` into the `update` folder next to the app and open
  Settings → Install and restart.

Installing renames the running exe to `*.old`, puts the new one in place and restarts; the old file is deleted on the next start.
To publish: bump `version` in `Cargo.toml`, build, create a GitHub release tagged `vX.Y.Z` and attach the `.exe`.

## VS Code card (file / project) and custom timer

Tick **Show the file/project open in VS Code** on a profile and use `{file}`, `{workspace}`, `{lang}`:
Details `In {workspace}`, State `Working on {file}`, large image `{lang}`, small image `vscode`.
The names are read **locally** from the title of the focused VS Code window (Windows only, no extension, no network);
they are shown on your Discord profile only if you use these placeholders.

For the cursor position and problem count install the optional extension in `vscode-extension/`
(`code --install-extension discord-activity-studio-bridge-0.1.1.vsix`, or build it with `npx @vscode/vsce package`).
It writes `{line}` `{col}` `{problems}` `{errors}` `{warnings}` of the focused window to
`%LOCALAPPDATA%\DiscordActivityStudio\editor-state.json` — a local file, no network, no file contents. Example:
Details `In {workspace} - {problems} problems found`, State `Working on {file}:{line}:{col}`. Large-image keys used: js, ts, python, rust, html, css, json,
markdown, csharp, c, cpp, java, go, php, ruby, shell, yaml, sql, vue, godot, code (upload one image per key to your
Discord application).

The timer can start at a value you choose (Time tab → "Start counting at", e.g. 00:01:40).
