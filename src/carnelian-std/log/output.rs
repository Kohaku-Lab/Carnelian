//! The destination and format of a message from `std.logging`.

use std::io::{self, Write};
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::SystemTime;

use ::log::kv::{Error, Source, VisitSource};
use ::log::{logger, max_level, Level, LevelFilter, Metadata, Record, STATIC_MAX_LEVEL};

use super::record::line;
use super::timestamp::utc;
use crate::Dict;

/// The lowest level written to standard error, initially WARNING.
static MINIMUM: AtomicU8 = AtomicU8::new(30);

/// Sets the level of standard error, leaving the Rust logger alone.
pub fn set_level(level: i64) {
    MINIMUM.store(level as u8, Ordering::Relaxed);
}

/// The default threshold for standard error.
pub fn level() -> i64 {
    i64::from(MINIMUM.load(Ordering::Relaxed))
}

/// The severity for Rust and its name in Carnelian.
fn severity(value: i64) -> Option<(Level, &'static str)> {
    match value {
        10 => Some((Level::Debug, "DEBUG")),
        20 => Some((Level::Info, "INFO")),
        30 => Some((Level::Warn, "WARNING")),
        40 => Some((Level::Error, "ERROR")),
        _ => None,
    }
}

/// Where a message goes once it passes the filters.
enum Destination {
    Stderr(&'static str),
    Host(Level),
}

/// The destination for this level and module, or none when filtered out.
fn destination(value: i64, module: &str, minimum: Option<i64>) -> Option<Destination> {
    let (severity, label) = severity(value)?;
    let maximum = max_level();
    if maximum == LevelFilter::Off {
        return (value >= minimum.unwrap_or_else(level)).then_some(Destination::Stderr(label));
    }

    if severity > STATIC_MAX_LEVEL || severity > maximum {
        return None;
    }
    let meta = Metadata::builder().level(severity).target(module).build();
    logger().enabled(&meta).then_some(Destination::Host(severity))
}

/// Whether a message at this level would reach standard error or the host.
pub fn is_enabled(value: i64, module: &str, minimum: Option<i64>) -> bool {
    destination(value, module, minimum).is_some()
}

/// The line that standard error would receive, without the time.
pub fn format_record(
    value: i64,
    message: &str,
    module: &str,
    fields: &Dict<String, String>,
) -> String {
    let (_, label) = severity(value).expect("expected DEBUG, INFO, WARNING or ERROR");
    line(label, message, module, fields)
}

/// The original keys and values in the order of the record.
struct Fields<'a>(&'a Dict<String, String>);

impl Source for Fields<'_> {
    /// Gives the host each pair as unformatted strings.
    fn visit<'a>(&'a self, visitor: &mut dyn VisitSource<'a>) -> Result<(), Error> {
        for (key, value) in self.0 {
            visitor.visit_pair(key.as_str().into(), value.as_str().into())?;
        }
        Ok(())
    }
}

/// Delivers a message and its fields to the host or to standard error.
pub fn emit(
    value: i64,
    message: &str,
    module: &str,
    fields: &Dict<String, String>,
    minimum: Option<i64>,
) {
    match destination(value, module, minimum) {
        None => {}
        Some(Destination::Stderr(label)) => {
            let now = utc(SystemTime::now());
            let record = line(label, message, module, fields);
            let _ = writeln!(io::stderr().lock(), "{now} {record}");
        }

        Some(Destination::Host(severity)) => {
            let fields = Fields(fields);
            let mut record = Record::builder();
            record.level(severity).target(module).module_path(Some(module)).key_values(&fields);

            logger().log(&record.args(format_args!("{message}")).build());
        }
    }
}
