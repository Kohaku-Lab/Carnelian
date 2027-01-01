//! Files that several processes share.

use std::sync::atomic::{AtomicBool, Ordering};
use std::{env, fs, process, thread};

use crate::cargo::files::publish;

/// A reader finds one of the texts while two others write, and never a part of it.
#[test]
fn who_reads_a_published_file_finds_all_of_it() {
    let folder = env::temp_dir().join(format!("carnelian-publish-{}", process::id()));
    let path = folder.join("crate.json");
    let texts = ["a".repeat(2_000_000), "b".repeat(1_000_000)];
    publish(&path, &texts[0]).unwrap();

    let is_done = AtomicBool::new(false);
    let (path, texts, is_done) = (&path, &texts, &is_done);
    thread::scope(|scope| {
        let reader = scope.spawn(move || {
            let mut partial = 0;
            while !is_done.load(Ordering::Relaxed) {
                let found = fs::read_to_string(path).unwrap();
                partial += usize::from(!texts.contains(&found));
            }
            partial
        });

        let write = move || (1..200).for_each(|turn| publish(path, &texts[turn % 2]).unwrap());
        let writers = [scope.spawn(write), scope.spawn(write)];
        for writer in writers {
            writer.join().unwrap();
        }
        is_done.store(true, Ordering::Relaxed);
        assert_eq!(reader.join().unwrap(), 0);
    });

    assert_eq!(fs::read_dir(&folder).unwrap().count(), 1, "a draft is left");
    fs::remove_dir_all(folder).unwrap();
}
