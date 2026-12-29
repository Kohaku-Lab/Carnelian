// Starts `carnelian serve` beside the editor, which says what is wrong while somebody writes.

const vscode = require("vscode");
const { LanguageClient } = require("vscode-languageclient/node");

const NAME = "Carnelian";

let client;

/** Starts the server, or says how to get it. */
async function start() {
  const [command, ...first] = vscode.workspace.getConfiguration("carnelian").get("command");
  const server = { command, args: [...first, "serve"] };
  const files = { documentSelector: [{ language: "carnelian", scheme: "file" }] };
  client = new LanguageClient("carnelian", NAME, server, files);

  try {
    await client.start();
  } catch {
    client = undefined;
    const settings = "Open the setting";
    const said = `\`${[command, ...first].join(" ")}\` does not run. Install Carnelian, or say where it is.`;
    if ((await vscode.window.showErrorMessage(said, settings)) === settings) {
      vscode.commands.executeCommand("workbench.action.openSettings", "carnelian.command");
    }
  }
}

/** Ends the server, if one runs. */
async function stop() {
  const running = client;
  client = undefined;
  await running?.stop();
}

/** Ends the server, and starts another one. */
async function restart() {
  await stop();
  await start();
}

/** What VS Code calls when the first `.crn` file is opened. */
async function activate(context) {
  context.subscriptions.push(
    vscode.commands.registerCommand("carnelian.restart", restart),
    vscode.workspace.registerTextDocumentContentProvider("carnelian", {
      provideTextDocumentContent(uri) {
        const module = uri.path.replace(/^\/std\//, "").replace(/\.crn$/, "");
        return client?.sendRequest("carnelian/stdlib", { module });
      },
    }),
    vscode.workspace.onDidChangeConfiguration((change) => {
      if (change.affectsConfiguration("carnelian.command")) {
        restart();
      }
    }),
  );
  await start();
}

module.exports = { activate, deactivate: stop };
