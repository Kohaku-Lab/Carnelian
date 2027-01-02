//! Files that several processes share.

use std::io::ErrorKind;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::{env, fs, process, thread};

use crate::cargo::files::publish;

/// How often a reader finds something else than one of the texts, until the writers are done.
fn partial_reads(path: &Path, texts: &[String], is_done: &AtomicBool) -> usize {
    let mut partial = 0;
    while !is_done.load(Ordering::Relaxed) {
        match fs::read_to_string(path) {
            Ok(found) => partial += usize::from(!texts.contains(&found)),
            // Windows may have no file of this name, or not open it, while another one takes its place.
            Err(why) => {
                let is_known = [ErrorKind::NotFound, ErrorKind::PermissionDenied];
                assert!(is_known.contains(&why.kind()), "{why}");
            }
        }
    }
    partial
}

/// A reader finds one of the texts or no file while two others write, and never a part of it.
#[test]
fn who_reads_a_published_file_finds_all_of_it() {
    let folder = env::temp_dir().join(format!("carnelian-publish-{}", process::id()));
    let path = folder.join("crate.json");
    let texts = ["a".repeat(2_000_000), "b".repeat(1_000_000)];
    publish(&path, &texts[0]).unwrap();

    let is_done = AtomicBool::new(false);
    thread::scope(|scope| {
        let reader = scope.spawn(|| partial_reads(&path, &texts, &is_done));
        let write = || (1..200).try_for_each(|turn| publish(&path, &texts[turn % 2]));
        let writers = [scope.spawn(write), scope.spawn(write)];

        let written = writers.map(|writer| writer.join());
        is_done.store(true, Ordering::Relaxed);
        assert_eq!(reader.join().unwrap(), 0);
        written.into_iter().for_each(|done| done.unwrap().unwrap());
    });

    assert!(texts.contains(&fs::read_to_string(&path).unwrap()));
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 1, "a draft is left");
    fs::remove_dir_all(folder).unwrap();
}
