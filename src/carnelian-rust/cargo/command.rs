//! `carnelian cargo ...`: cargo, with the errors of rustc at the line of the `.crn` file.

use std::io::{self, BufRead, BufReader, IsTerminal, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};

use crate::cargo::messages::{shown, Shown};

/// The commands of cargo that compile, and can say what rustc says as JSON.
const COMPILES: [&str; 11] =
    ["b", "bench", "build", "c", "check", "clippy", "r", "run", "rustc", "t", "test"];

/// Runs cargo with these arguments. Gives its exit code.
pub fn cargo(args: &[&str], out: &mut dyn Write, err: &mut dyn Write) -> io::Result<i32> {
    let compiles = args.first().is_some_and(|name| COMPILES.contains(name));
    let has_format = args.iter().any(|arg| arg.starts_with("--message-format"));
    if !compiles || has_format {
        let status = Command::new("cargo").args(args).status()?;
        return Ok(status.code().unwrap_or(1));
    }

    // Colors are for a terminal.
    let format = match io::stderr().is_terminal() {
        true => "--message-format=json-diagnostic-rendered-ansi",
        false => "--message-format=json",
    };

    let mut child = Command::new("cargo")
        .arg(args[0])
        .arg(format)
        .args(&args[1..])
        .stdout(Stdio::piped())
        .spawn()?;

    // Paths in a message begin where the workspace does.
    let folder = workspace(args)?;
    if let Some(said) = child.stdout.take() {
        for line in BufReader::new(said).lines() {
            let line = line?;

            match shown(&line, &folder) {
                Shown::Other => writeln!(out, "{line}")?,
                Shown::Nothing => {}
                Shown::Message { text, .. } => writeln!(err, "{}", text.trim_end())?,
            }
        }
    }
    Ok(child.wait()?.code().unwrap_or(1))
}

/// The folder of the workspace that cargo works in.
fn workspace(args: &[&str]) -> io::Result<PathBuf> {
    let mut command = Command::new("cargo");
    command.args(["locate-project", "--workspace", "--message-format=plain"]);

    // The same project, when the arguments name one.
    if let Some(at) = args.iter().position(|arg| arg.starts_with("--manifest-path")) {
        let count = if args[at].contains('=') { 1 } else { 2 };
        command.args(args[at..].iter().take(count));
    }

    let said = command.output()?.stdout;
    let manifest = PathBuf::from(String::from_utf8_lossy(&said).trim());
    Ok(manifest.parent().map(PathBuf::from).unwrap_or_default())
}
