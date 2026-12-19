# Discord Activity Studio Bridge

Optional VS Code extension for Discord Activity Studio. It adds the
placeholders `{line}` `{col}` `{problems}` `{errors}` `{warnings}`.

- Writes the active file name, workspace name, cursor line/column and error /
  warning counts to `%LOCALAPPDATA%\DiscordActivityStudio\editor-state.json`.
- **Local only.** No network access, no file contents are read or stored.
- Only the focused VS Code window writes; the app ignores data older than 20 s.
- Turn off with the setting `discordActivityStudio.enabled`.

Install: `code --install-extension discord-activity-studio-bridge-0.1.0.vsix`
(or Extensions panel → `…` → Install from VSIX), then reload VS Code.

Example profile: Details `In {workspace} - {problems} problems found`,
State `Working on {file}:{line}:{col}`.
