//! The destination and format of a message from `std.logging`.

use std::io::{self, Write};
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use ::log::{logger, max_level, Level, LevelFilter, Record, STATIC_MAX_LEVEL};

/// The lowest level written to standard error, initially WARNING.
static MINIMUM: AtomicU8 = AtomicU8::new(30);

/// Sets the level of standard error, leaving the Rust logger alone.
pub fn set_level(level: i64) {
    MINIMUM.store(level as u8, Ordering::Relaxed);
}

/// Delivers a message to the host or, when logging is off, to standard error.
pub fn emit(level: i64, message: &str, module: &str) {
    let (severity, label) = match level {
        10 => (Level::Debug, "DEBUG"),
        20 => (Level::Info, "INFO"),
        30 => (Level::Warn, "WARNING"),
        40 => (Level::Error, "ERROR"),
        _ => return,
    };

    let maximum = max_level();
    if maximum == LevelFilter::Off {
        if level >= i64::from(MINIMUM.load(Ordering::Relaxed)) {
            stderr(label, message, module);
        }
        return;
    }

    if severity > STATIC_MAX_LEVEL || severity > maximum {
        return;
    }

    let host = logger();
    let mut record = Record::builder();
    record.level(severity).target(module).module_path(Some(module));
    if host.enabled(record.build().metadata()) {
        host.log(&record.args(format_args!("{message}")).build());
    }
}

/// Writes the Unix time in seconds with milliseconds, the level, the module and the message.
fn stderr(label: &str, message: &str, module: &str) {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    let (seconds, millis) = (now.as_secs(), now.subsec_millis());
    let _ = writeln!(io::stderr().lock(), "{seconds}.{millis:03} {label} {module}: {message}");
}
