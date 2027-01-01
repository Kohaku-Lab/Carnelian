//! `carnelian cargo ...`: cargo, with the errors of rustc at the line of the `.crn` file.

use std::io::{self, BufRead, BufReader, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use crate::cargo::messages::{shown, Shown};

/// The commands of cargo that compile, and can say what rustc says as JSON.
const COMPILES: [&str; 11] =
    ["b", "bench", "build", "c", "check", "clippy", "r", "run", "rustc", "t", "test"];

/// A failure to start Cargo, as distinct from what Cargo reports after it starts.
fn launch_error(why: io::Error) -> io::Error {
    let message = match why.kind() {
        io::ErrorKind::NotFound => {
            "cannot find `cargo`; install Rust from https://rustup.rs or put `cargo` on PATH"
                .to_owned()
        }
        _ => format!("cannot start `cargo`: {why}"),
    };
    io::Error::new(why.kind(), message)
}

/// The output of a Cargo command run on behalf of the compiler.
pub(super) fn output(command: &mut Command) -> io::Result<Output> {
    command.output().map_err(launch_error)
}

/// Runs cargo with these arguments. Gives its exit code.
pub fn cargo(args: &[&str], out: &mut dyn Write, err: &mut dyn Write) -> io::Result<i32> {
    let compiles = args.first().is_some_and(|name| COMPILES.contains(name));
    let has_format = args.iter().any(|arg| arg.starts_with("--message-format"));
    if !compiles || has_format {
        let status = Command::new("cargo").args(args).status().map_err(launch_error)?;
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
        .spawn()
        .map_err(launch_error)?;

    // Paths in a message begin where the workspace does.
    let folder = workspace(args)?;
    if let Some(said) = child.stdout.take() {
        let mut said = BufReader::new(said);
        messages(&mut said, &folder, out, err)?;
        pass_on(&mut said, out)?;
    }
    Ok(child.wait()?.code().unwrap_or(1))
}

/// Shows what cargo says, up to the end of the build.
fn messages(
    said: &mut impl BufRead,
    folder: &Path,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> io::Result<()> {
    let mut line = Vec::new();

    while said.read_until(b'\n', &mut line)? > 0 {
        match shown(&String::from_utf8_lossy(&line), folder) {
            Shown::Finished => return Ok(()),
            Shown::Nothing => {}
            Shown::Other => out.write_all(&line)?,
            Shown::Message { text, .. } => writeln!(err, "{}", text.trim_end())?,
        }
        line.clear();
    }
    Ok(())
}

/// Gives on what the program writes, byte by byte, and as soon as it does.
fn pass_on(said: &mut impl BufRead, out: &mut dyn Write) -> io::Result<()> {
    loop {
        let some = said.fill_buf()?;
        if some.is_empty() {
            return Ok(());
        }

        out.write_all(some)?;
        out.flush()?;
        let count = some.len();
        said.consume(count);
    }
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

    let said = output(&mut command)?.stdout;
    let manifest = PathBuf::from(String::from_utf8_lossy(&said).trim());
    Ok(manifest.parent().map(PathBuf::from).unwrap_or_default())
}
