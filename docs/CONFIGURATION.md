# Configuration

## Locations

| What | Windows path |
|---|---|
| Config | `%APPDATA%\DiscordActivityStudio\config.json` |
| Previous config (written on each save) | `%APPDATA%\DiscordActivityStudio\config.json.bak` |
| Unreadable config moved aside | `%APPDATA%\DiscordActivityStudio\config.json.corrupt-YYYYMMDD-HHMMSS` |
| Copy of a config from a newer version | `%APPDATA%\DiscordActivityStudio\config.json.vN.bak` |
| Logs | `%LOCALAPPDATA%\DiscordActivityStudio\logs\app.log` (rotated to `app.log.1` at 1 MiB) |

Set `DISCORD_ACTIVITY_STUDIO_CONFIG_DIR` to use another folder (portable use or testing). Logs then go to `<folder>\logs`.

The exact path is shown in **Settings → Config file** with an **Open folder** button.

## Schema version 2

```json
{
  "schema_version": 2,
  "settings": {
    "application_id": "123456789012345678",
    "start_with_windows": false,
    "start_with_last_profile": false,
    "minimize_to_tray_on_close": true,
    "discord_target": "all",
    "auto_switch": false,
    "accounts": [
      { "account_id": "123456789012345678", "name": "alice", "mode": "follow" },
      { "account_id": "234567890123456789", "name": "bob", "mode": "profile", "profile_id": "0f0c3b0e-…" }
    ],
    "language": "thai",
    "accent_color": "#2DD4BF"
  },
  "profiles": [
    {
      "id": "0f0c3b0e-…",
      "name": "เขียนโค้ด",
      "enabled": true,
      "activity_type": "playing",
      "activity_name": "",
      "details": "กำลังเขียนโค้ด",
      "state": "อยู่ในโหมดโฟกัส",
      "large_image_key": "",
      "large_image_text": "",
      "small_image_key": "",
      "small_image_text": "",
      "show_elapsed": true,
      "buttons": [ { "label": "GitHub", "url": "https://github.com" } ]
    }
  ],
  "selected_profile_id": "0f0c3b0e-…",
  "auto_rules": [
    { "id": "…", "pattern": "Code.exe|Code - Insiders.exe", "profile_id": "0f0c3b0e-…", "enabled": true }
  ]
}
```

| Field | Values / limits |
|---|---|
| `application_id` | 17–20 digits (Discord snowflake). Public, not a secret. Empty until set. |
| `discord_target` | `all` (default): send to every running Discord client; `first`: only the first one found |
| `auto_switch` | `false` (default). When `true`, a background thread lists running process *names* every ~3 s and applies the first matching `auto_rules` entry |
| `accounts[]` | One entry per Discord account seen over IPC (`account_id` = Discord user id, or `pipe-N` when unknown). `mode`: `follow` (default, shows the applied profile), `profile` (always shows `profile_id`), `off` (shows nothing) |
| `auto_rules[]` | In priority order (first match wins). `pattern`: process names separated by `\|` or `,`, case-insensitive, `*` wildcard, `.exe` optional. Rules whose profile is deleted are removed |
| `language` | `thai`, `english` |
| `accent_color` | `#RRGGBB` |
| `activity_type` | `playing`, `listening`, `watching`, `competing` |
| `activity_name`, `details`, `state`, `*_image_text` | empty, or 2–128 characters, no control characters |
| `*_image_key` | empty, an asset name (≤ 256, no spaces), or an `https://` URL |
| `show_elapsed` | `true` sends `timestamps.start` = time of Apply (re-applying the live profile keeps the timer) |
| `buttons` | at most 2; label 1–32 characters; URL `https://` only, ≤ 512, no embedded credentials |

Auto-switch is edge-triggered: a profile is applied only when the winning rule *changes*, so a manual Apply is
never fought. When no rule matches any more the app returns to the profile applied by hand, or clears the activity.
Process names are compared in memory only; they are never written to disk, logged or sent anywhere.

There is no token field and the app never reads one.

## Loading rules

1. **Missing file** → six starter presets are created and saved.
2. **Not JSON / not an object / unreadable** → the file is renamed to `config.json.corrupt-…`, presets are loaded and saved, the status bar says so.
3. **Version 1** (`"version": 1`, or no version but an `activities` array) → migrated in memory, then saved as version 2.
4. **Newer version** (`schema_version` > 2) → loaded as far as possible, a copy is kept as `config.json.vN.bak`.
5. **Partly invalid** → each section is read on its own: a bad `settings` block falls back to defaults, a bad profile is skipped, duplicate/empty ids are regenerated, empty names are filled, more than two buttons are cut to two, an invalid accent is reset, a dangling selection is moved to the first profile. Details are written to the log.
6. **Unknown keys** at the top level, in `settings`, in each profile and in each button are kept and written back.

## Saving

Changes are saved 600 ms after the last edit, and on exit. Each save:
writes `config.json.tmp` → `fsync` → copies the current file to `config.json.bak` → renames the temp file over `config.json`
(`MoveFileExW` with replace on Windows). An interrupted save leaves either the old or the new file, never a half-written one.

## Version 1 layout (migrated automatically)

```json
{ "version": 1, "client_id": "…", "minimize_to_tray": true, "autostart": false,
  "restore_last": false, "language": "th", "accent": "#22D3EE", "selected": "id",
  "activities": [ { "id": "…", "title": "…", "type": "playing", "name": "…",
    "details": "…", "state": "…", "large_image": "…", "large_text": "…",
    "small_image": "…", "small_text": "…", "timestamp": true, "enabled": true,
    "button1_label": "…", "button1_url": "…", "button2_label": "…", "button2_url": "…" } ] }
```

## Start with Windows

Stored as the value `DiscordActivityStudio` under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`,
data `"<path to exe>" --minimized`. The registry is the source of truth: on start the setting is
read back from it. If the exe is moved, the setting shows as off until it is switched on again.

## Now playing fields

- `profiles[].use_now_playing` (bool, default false)
- `settings.lookup_cover`, `settings.lookup_lyrics` (bool, default false; online lookups, opt-in)
- `settings.media_app_filter` (string, default `"spotify"`; empty = any player)
- `settings.update_repo` (string, default `coolboy450/discord-activity-studio`)
- `profiles[].use_editor` (bool, default false), `profiles[].elapsed_offset_secs` (number, default 0)
- `settings.editor_app_filter` (string, default `"code"`)
