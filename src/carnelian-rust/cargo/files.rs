//! Files of a project.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use std::{fs, io, process, thread};

/// Writes a file, unless it says that already. Cargo builds again what is newer than before.
pub fn renew(path: &Path, text: &str) -> io::Result<()> {
    match fs::read_to_string(path) {
        Ok(there) if there == text => Ok(()),
        _ => {
            path.parent().map_or(Ok(()), fs::create_dir_all)?;
            fs::write(path, text)
        }
    }
}

/// How many drafts this process began, so that each has a name of its own.
static DRAFTS: AtomicU64 = AtomicU64::new(0);

/// Writes a file that other processes read at the same time: they find all of the text, or none.
pub fn publish(path: &Path, text: &str) -> io::Result<()> {
    path.parent().map_or(Ok(()), fs::create_dir_all)?;
    let number = DRAFTS.fetch_add(1, Ordering::Relaxed);
    let mut draft = path.as_os_str().to_owned();
    draft.push(format!(".{}.{number}.draft", process::id()));

    let done = fs::write(&draft, text).and_then(|()| replace(draft.as_ref(), path));
    done.inspect_err(|_| drop(fs::remove_file(&draft)))
}

/// Gives a draft the name of the file. Windows refuses that while another process opens or replaces the file,
/// so it is asked again for about a second.
fn replace(draft: &Path, path: &Path) -> io::Result<()> {
    for _ in 0..100 {
        match fs::rename(draft, path) {
            Err(why) if cfg!(windows) && why.kind() == io::ErrorKind::PermissionDenied => {
                thread::sleep(Duration::from_millis(10));
            }
            done => return done,
        }
    }
    fs::rename(draft, path)
}

/// Rust as rustfmt writes it for a project that has the folder `near`, or as it is where there is no rustfmt.
pub fn formatted(text: String, near: &Path) -> String {
    let made = || -> io::Result<String> {
        let mut command = Command::new("rustfmt");
        command.args(["--edition", "2021"]).current_dir(near);
        command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());

        // It reads all of the text before it says anything.
        let mut running = command.spawn()?;
        if let Some(mut to) = running.stdin.take() {
            to.write_all(text.as_bytes())?;
        }
        let done = running.wait_with_output()?;
        match done.status.success() {
            true => String::from_utf8(done.stdout).map_err(io::Error::other),
            false => Err(io::Error::other("rustfmt failed")),
        }
    };
    made().unwrap_or(text)
}

/// The files with this ending in a folder and below it, in order. Folders of cargo and git, and other
/// projects, are left out.
pub fn below(folder: &Path, ending: &str) -> io::Result<Vec<PathBuf>> {
    let mut paths: Vec<PathBuf> =
        fs::read_dir(folder)?.map(|one| Ok(one?.path())).collect::<io::Result<_>>()?;
    paths.sort();

    let mut found = Vec::new();
    for path in paths {
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if !path.is_dir() {
            found.extend(path.extension().is_some_and(|end| end == ending).then_some(path));
            continue;
        }

        let is_own = name != "target" && !name.starts_with('.');
        if is_own && !path.join("Cargo.toml").exists() {
            found.extend(below(&path, ending)?);
        }
    }
    Ok(found)
}

/// Points out Rust submodules that omit the Carnelian files beside them.
pub fn missing_includes(root: &Path, groups: &[(PathBuf, Vec<PathBuf>)]) -> io::Result<()> {
    let mut missing = Vec::new();
    for (_, programs) in groups.iter().skip(1) {
        let Some(folder) = programs.first().and_then(|p| p.parent()) else { continue };
        if folder.with_extension("crn").is_file() {
            continue;
        }

        let modules = [folder.join("mod.rs"), folder.with_extension("rs")];
        if let Some(parent) = modules.iter().find(|path| path.is_file()) {
            let inner = folder.strip_prefix(root).unwrap().display().to_string().replace('\\', "/");
            missing.push((parent.clone(), format!("/{inner}/carnelian.rs")));
        }
    }

    if missing.is_empty() {
        return Ok(());
    }
    for file in below(root, "rs")? {
        let Ok(text) = fs::read_to_string(file) else { continue };
        missing.retain(|(_, path)| !text.contains(path.as_str()));
    }

    for (parent, path) in missing {
        let line = format!("include!(concat!(env!(\"OUT_DIR\"), \"{path}\"));");
        println!("cargo::warning=add `{line}` to {}", parent.display());
    }
    Ok(())
}

/// The name of the module for a file.
pub fn module_name(path: &Path) -> io::Result<String> {
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    let is_letter = |one: char| one.is_alphanumeric() || one == '_';

    if name == "super"
        || name.starts_with(|one: char| one.is_numeric())
        || !name.chars().all(is_letter)
    {
        let message = format!("{} cannot be the name of a module", path.display());
        return Err(io::Error::new(io::ErrorKind::InvalidInput, message));
    }
    Ok(crate::layout::module_name(&name))
}
