# Discord setup

Discord Activity Studio talks only to the **Discord Desktop app running on the same PC**, through
Discord's local RPC pipe (`\\.\pipe\discord-ipc-0` … `-9`). It sends the Application ID and the
activity. It never asks for, reads or stores a Discord account token, does not log in as you,
does not automate the Discord window, and sends nothing to any server.

## 1. Create a Discord application (one time)

1. Open <https://discord.com/developers/applications> and sign in in your browser.
2. **New Application** → give it a name. **This name is what Discord shows** as the activity title
   (e.g. "Playing **My Status**"), so pick it carefully. The *Activity name* field in the app is sent
   too, but Discord normally displays the application name.
3. On **General Information**, copy **Application ID** (17–20 digits).
   This ID is public information, not a secret. Do not copy the *Public Key*, and never use a bot token.

## 2. Upload images (optional)

**Rich Presence → Art Assets → Add Image(s)**. The name you give each image is its *image key*.
Type that key into *Large image key* / *Small image key*. Newly uploaded assets can take several
minutes to appear. You can also enter an `https://` image URL instead of a key.

## 3. Configure the app

1. Start **Discord Desktop** (the browser version has no local RPC).
2. Open Discord Activity Studio → **ตั้งค่า / Settings** → paste the Application ID.
3. Select a profile → **Apply** (or Ctrl+Enter).

Discord → User Settings → **Activity Privacy** → "Share your detected activities with others" must be
on, otherwise other people will not see the status.

## Several Discord clients at once

Each running Discord client (Stable, PTB, Canary, or a second instance) has its own endpoint
`discord-ipc-0` … `-9`, and only the client that receives the activity shows it in its own window.
By default the app sends to **every** Discord it finds, and picks up one started later on the next Apply.
**Settings → ส่งสถานะไปที่ / Send activity to** can limit it to the first client found.
Other people see one activity per account either way.

## Different activity per Discord account

When several Discord accounts run at once (for example Stable and PTB, or a second instance), press **Connect**:
Discord reports which account each client belongs to, and **Settings → บัญชี Discord ที่เจอ** lists them. Choose
for each account: follow the applied profile (default), always show one profile, or show nothing. This uses only the
account id and name that the local IPC handshake returns; no token is involved. If Discord does not report the
account, the client is listed as `Discord #N` (stable only while the same client order is used).

## Dev pack images

The dev-pack profiles use these image keys for *Large image key*; upload matching art assets named exactly:
`vscode`, `jetbrains`, `visualstudio`, `terminal`, `git`, `docker`, `database`, `api`, `gamedev`, `docs`, `ai`.
Without an asset of that name Discord shows no image (the text still works).

## Troubleshooting

| Message | Cause / fix |
|---|---|
| ไม่พบ Discord Desktop / Discord Desktop is not running | Start Discord Desktop, then press **Connect** or **Apply**. Discord running as Administrator while this app is not (or the reverse) also hides the pipe. |
| Discord ไม่รู้จัก Application ID นี้ / does not recognise this Application ID | Close code 4000: re-copy the Application ID from General Information. |
| Discord ปฏิเสธคำขอ / rejected the request | A field broke Discord's rules (the error text says which). The app validates first, so this is rare. |
| การเชื่อมต่อกับ Discord ขาด / Lost the connection | Discord was closed or restarted. The next Apply reconnects automatically. |
| Buttons do not show | Discord shows buttons only to other people, never on your own profile. |
| Image does not show | Check the key matches the asset name exactly; wait for new assets to propagate. |

When the app quits it clears the activity; Discord also clears it as soon as the connection closes.
