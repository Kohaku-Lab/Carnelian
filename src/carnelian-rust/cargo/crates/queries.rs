//! Cargo metadata shared between checks while the manifests and lockfile stay the same.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::SystemTime;

use crate::cargo::command::output;
use crate::cargo::crates::metadata::cargo;
use crate::imports::Json;

/// The metadata of one package, with the files that determine it.
struct Reply {
    data: Rc<Json>,
    files: Vec<(PathBuf, Option<SystemTime>)>,
}

thread_local! {
    static QUERIES: RefCell<BTreeMap<(PathBuf, Option<String>), Reply>> = const { RefCell::new(BTreeMap::new()) };
}

/// When this file changed, or nothing if it is absent.
fn modified(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|one| one.modified()).ok()
}

/// The declared dependencies alone or their resolved versions too.
pub fn metadata(folder: &Path, target: Option<&str>) -> Result<Rc<Json>, String> {
    let key = (folder.to_owned(), target.map(str::to_owned));
    QUERIES.with_borrow_mut(|queries| {
        if let Some(reply) = queries.get(&key) {
            if reply.files.iter().all(|(path, seen)| modified(path) == *seen) {
                return Ok(reply.data.clone());
            }
        }

        let mut command = cargo();
        command.args(["metadata", "--format-version", "1"]).current_dir(folder);
        if let Some(triple) = target {
            command.args(["--filter-platform", triple]);
        } else {
            command.arg("--no-deps");
        }
        let asked = output(&mut command).map_err(|why| why.to_string())?;
        if !asked.status.success() {
            return Err(String::from_utf8_lossy(&asked.stderr).into_owned());
        }

        let text = String::from_utf8_lossy(&asked.stdout);
        let data =
            Rc::new(Json::read(&text).ok_or("cargo writes in a form that nobody knows here")?);
        let root = Path::new(data.get("workspace_root").text());
        let paths = [root.join("Cargo.toml"), root.join("Cargo.lock")];
        let local = data.get("packages").items().iter().filter(|p| *p.get("source") == Json::Null);
        let manifests = local.map(|p| PathBuf::from(p.get("manifest_path").text()));
        let files = paths.into_iter().chain(manifests).map(|p| (p.clone(), modified(&p))).collect();
        queries.insert(key, Reply { data: data.clone(), files });
        Ok(data)
    })
}
