//! The shared Ctrl+C flag and its process-wide handler.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

/// Start watching on first use and report whether an interrupt has arrived.
pub fn interrupted() -> bool {
    static WATCH: OnceLock<Result<(), ctrlc::Error>> = OnceLock::new();
    static INTERRUPTED: AtomicBool = AtomicBool::new(false);

    let installed = WATCH.get_or_init(|| {
        ctrlc::try_set_handler(|| {
            if INTERRUPTED.swap(true, Ordering::Relaxed) {
                std::process::exit(130);
            }
        })
    });

    if let Err(error) = installed {
        panic!("cannot watch for Ctrl+C: {error}");
    }
    INTERRUPTED.load(Ordering::Relaxed)
}
