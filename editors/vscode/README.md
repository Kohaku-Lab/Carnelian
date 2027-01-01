# Carnelian for VS Code

Colors for `.crn` files, and what is wrong with them while you write: each mistake at its place, with the words that repair
it. Names that a file takes from another one are checked against what is written there now, saved or not.

Hover over a name for its type or signature. Go to Definition (F12) follows imports and opens the embedded
standard library read-only. Outline shows the classes, fields, methods and functions in the file.
Type `.` after an object for its members or `from std.` for modules. In a call the editor highlights the
current parameter, including a named argument. Quick Fix can add `mutable` to a parameter or handle a
failing call with `or stop` or, when the function already declares the error, `or raise`.

Find All References (Shift+F12) follows imports across the workspace. Rename Symbol (F2) updates locals,
functions, parameters, classes, fields and methods. It follows keyword arguments and overrides, and keeps
explicit import aliases. Open the project folder to rename across files.

The editor checks the proposed changes together before offering them. If a name is exported to Python, used
in Rust or affected by a check error, it explains why it cannot safely rename it.

It needs the command `carnelian`. When that is not on the path, the setting `carnelian.command` says where it is:

```json
"carnelian.command": ["C:/shop/.venv/Scripts/carnelian.exe"]
```

`["python", "-m", "carnelian"]` works, too. After an update, the command *Carnelian: Start the server again* takes the new one.

## Build it

The extension is not on the Marketplace yet. You need [Node.js](https://nodejs.org), and `code` on the path:

```sh
cd editors/vscode
npm install
npm test
npm run package
code --install-extension carnelian-0.0.1.vsix
```

*Format Document* lays a file out as `carnelian format` does. With `"editor.formatOnSave": true` in the settings that happens each
time a file is saved.

Other editors can start the same server: `carnelian serve` speaks the Language Server Protocol over standard input and output.
