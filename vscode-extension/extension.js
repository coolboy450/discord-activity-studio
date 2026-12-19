// Discord Activity Studio Bridge.
// Writes {file, workspace, line, col, errors, warnings} of the focused VS Code
// window to a JSON file on THIS computer. It never opens a network connection
// and never reads or stores file contents.
const vscode = require("vscode");
const fs = require("fs");
const os = require("os");
const path = require("path");

function stateFile() {
  const override = process.env.DISCORD_ACTIVITY_STUDIO_CONFIG_DIR;
  if (override) return path.join(override, "editor-state.json");
  let base;
  if (process.platform === "win32") {
    base = process.env.LOCALAPPDATA || path.join(os.homedir(), "AppData", "Local");
  } else if (process.platform === "darwin") {
    base = path.join(os.homedir(), "Library", "Application Support");
  } else {
    base = process.env.XDG_DATA_HOME || path.join(os.homedir(), ".local", "share");
  }
  return path.join(base, "DiscordActivityStudio", "editor-state.json");
}

// Settings / Welcome / terminal tabs have no text editor: keep the last file.
let lastEditor = null;

function snapshot() {
  const editor = vscode.window.activeTextEditor || lastEditor;
  if (vscode.window.activeTextEditor) lastEditor = vscode.window.activeTextEditor;
  let errors = 0;
  let warnings = 0;
  for (const [, diags] of vscode.languages.getDiagnostics()) {
    for (const d of diags) {
      if (d.severity === vscode.DiagnosticSeverity.Error) errors++;
      else if (d.severity === vscode.DiagnosticSeverity.Warning) warnings++;
    }
  }
  const folders = vscode.workspace.workspaceFolders;
  let workspace = vscode.workspace.name || (folders && folders[0] ? folders[0].name : "");
  workspace = workspace.replace(/ \(Workspace\)$/, "");
  const state = { v: 1, updated: Date.now(), file: "", workspace, errors, warnings };
  if (editor && !editor.document.isClosed) {
    const doc = editor.document;
    state.file = doc.isUntitled ? "Untitled" : path.basename(doc.fileName);
    state.line = editor.selection.active.line + 1;
    state.col = editor.selection.active.character + 1;
  }
  return state;
}

function activate(context) {
  const file = stateFile();
  let timer = null;

  const write = () => {
    timer = null;
    const cfg = vscode.workspace.getConfiguration("discordActivityStudio");
    // Only the focused window writes, so several windows do not fight.
    if (!cfg.get("enabled", true) || !vscode.window.state.focused) return;
    try {
      fs.mkdirSync(path.dirname(file), { recursive: true });
      const tmp = file + "." + process.pid + ".tmp";
      fs.writeFileSync(tmp, JSON.stringify(snapshot()));
      fs.renameSync(tmp, file);
    } catch (e) {
      console.error("Discord Activity Studio Bridge:", e && e.message);
    }
  };
  const soon = () => {
    if (!timer) timer = setTimeout(write, 700);
  };

  context.subscriptions.push(
    vscode.window.onDidChangeActiveTextEditor(soon),
    vscode.window.onDidChangeTextEditorSelection(soon),
    vscode.window.onDidChangeWindowState(soon),
    vscode.languages.onDidChangeDiagnostics(soon),
    vscode.workspace.onDidChangeWorkspaceFolders(soon),
    vscode.commands.registerCommand("discordActivityStudio.showStateFile", () =>
      vscode.window.showInformationMessage("State file: " + file)
    ),
    { dispose: () => timer && clearTimeout(timer) }
  );
  // Heartbeat: the app treats data older than 20 s as "VS Code not in use".
  const beat = setInterval(write, 5000);
  context.subscriptions.push({ dispose: () => clearInterval(beat) });
  write();
}

function deactivate() {
  try {
    fs.unlinkSync(stateFile());
  } catch (_) {
    /* already gone */
  }
}

module.exports = { activate, deactivate };
