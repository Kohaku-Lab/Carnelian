//! Count non-overlapping matches across a directory of files in parallel.

use std::path::{Path, PathBuf};

use clap::Parser;
use rayon::iter::{IntoParallelRefIterator, ParallelIterator};
use regex::bytes::Regex;
use walkdir::WalkDir;

/// The expression and root directory to search.
#[derive(Parser)]
struct Options {
    pattern: String,
    folder: String,
}

/// All regular files under the given directory.
fn files_under(folder: &str) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    for entry in WalkDir::new(folder) {
        let entry = entry.expect("cannot walk directory");
        if entry.file_type().is_file() {
            paths.push(entry.into_path());
        }
    }
    paths
}

/// Count matches in one file without requiring UTF-8.
fn matches(path: &Path, pattern: &Regex) -> usize {
    let data = std::fs::read(path).expect("cannot read file");
    pattern.find_iter(&data).count()
}

/// Read the expression once and let Rayon scan the files.
fn main() {
    let options = Options::parse();
    let pattern = Regex::new(&options.pattern).expect("invalid expression");
    let paths = files_under(&options.folder);
    let total: usize = paths.par_iter().map(|path| matches(path, &pattern)).sum();
    println!("files {} matches {total}", paths.len());
}
