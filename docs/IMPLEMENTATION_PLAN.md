# Implementation plan

Status legend: ✅ done and tested · ⚙️ done, compile-checked for Windows but not run on Windows · ⏳ not done

## Architecture

```
src/
  main.rs            entry point: logging, paths, eframe window (glow renderer)
  lib.rs             library root (everything below is testable without a window)
  model.rs           Config / Settings / Profile / ActivityButton (schema v2, unknown keys kept)
  presets.rs         six editable starter presets
  profiles.rs        create / duplicate / delete / rename / select / move
  validation.rs      Application ID, text lengths, https-only URLs, ≤ 2 buttons
  config_store.rs    load (lenient) → migrate v1→v2 → normalise; atomic save
  core.rs            AppCore: autosave debounce + Apply/Clear state machine
  discord/
    ipc.rs           local IPC protocol, PresenceClient trait, IpcClient, SystemConnector
    multi.rs         MultiClient: one IpcClient per running Discord (all / first only)
    payload.rs       Profile → activity object
    worker.rs        background thread owning the connection; commands in, events out
  autostart.rs       HKCU\…\Run registry value (Windows), Unsupported elsewhere
  i18n.rs            Thai / English strings (macro enforces both)
  icon.rs            window/tray icon drawn in code
  logging.rs         file logger with 1 MiB rotation
  paths.rs           %APPDATA% / %LOCALAPPDATA% via `dirs`
  app/               egui UI: theme, fonts, views, tray
tests/               integration tests (no Discord, no window required)
```

Data flow: UI edits `AppCore.config` → `mark_changed()` → saved 600 ms after the last edit.
Apply: `AppCore` validates → `IpcCommand::Apply` → worker thread connects if needed →
`SET_ACTIVITY` → `IpcEvent` → `AppCore.handle_event` → UI repaint. The UI thread never touches the pipe.

## Steps

1. ✅ Inspect workspace (empty), initialise Cargo project, pin crate versions (below).
2. ✅ Configuration model, starter presets, validation.
3. ✅ Config store: versioned schema, lenient loading, v1→v2 migration, corrupt-file backup, atomic write.
4. ✅ Discord IPC adapter behind `PresenceClient` / `Connector` traits; worker thread; retry once on a stale pipe.
5. ✅ Profile editor, live preview card (labelled PREVIEW), top bar, status bar, settings, delete confirmation.
6. ⚙️ System tray menu and Start with Windows (registry). Compiles and passes clippy for `x86_64-pc-windows-gnu`; not executed on Windows in this environment.
7. ✅ States: first run, empty list, no selection, invalid input (inline + Apply disabled with reason), busy, disconnected, Discord not running, save failed.
8. ✅ Tests, fmt, clippy (`-D warnings`, Linux and Windows targets), release build.
9. ⏳ Real Discord smoke test: no Discord client is available in the build environment (see README → ข้อจำกัด).

## Chosen crates (as locked in Cargo.lock)

| Crate | Version | Why |
|---|---|---|
| eframe / egui | 0.38.0 | Native UI. Default features off; `glow` renderer (smaller exe than wgpu), `system_fonts` as a glyph fallback |
| tray-icon | 0.28.0 | Windows notification-area icon and menu (Windows-only dependency) |
| winreg | 0.56.0 | Per-user `Run` key for Start with Windows (Windows-only) |
| serde / serde_json | 1.0.230 / 1.0.157 | JSON config; `preserve_order` keeps unknown keys in place |
| url | 2.5.9 | Strict URL parsing for buttons and image URLs |
| uuid | 1.29.3 | Profile ids |
| dirs | 7.0.0 | `%APPDATA%` / `%LOCALAPPDATA%` without hard-coded paths |
| chrono | 0.4 | Local time in status bar and log |
| log | 0.4.35 | Logging facade |
| tempfile (dev) | 3.27.0 | Temporary directories in tests |

### Why the IPC protocol is implemented here instead of using a crate

The protocol is small (8-byte header + JSON) and documented. Implementing it directly gives:
a `Connector` trait so tests run against scripted streams and a real socket pair;
typed errors for "Discord not running", "invalid Application ID" (close code 4000) and
rejected payloads; reading the nonce-matched reply so failures surface in the UI instead of
being silently ignored. It uses only `std` (`\\?\pipe\discord-ipc-N` on Windows, Unix sockets elsewhere).
