//! The functions, methods and errors that no program has to declare.

mod errors;
mod functions;
mod methods;

pub use errors::{families, family, ROOT_ERROR};
pub use functions::Function;
pub use methods::{
    Method, OF_BYTES, OF_DICTS, OF_FLOATS, OF_INTS, OF_LISTS, OF_SETS, OF_TEXTS, OF_TUPLES,
};

/// The errors of the language.
pub const ERRORS: [&str; 2] = ["IoError", "ParseError"];

/// The Rust representation of a built-in error.
pub fn error_path(name: &str) -> Option<&'static str> {
    match name {
        "IoError" => Some("std::io::Error"),
        "ParseError" => Some("crn::ParseError"),
        _ => None,
    }
}

/// The errors of Python that one of a program may be a kind of, as those below them act the same.
pub const PYTHON_ERRORS: [&str; 4] = ["ValueError", "TypeError", "IndexError", "RuntimeError"];

/// What is different in a kind of the others that Python has, if this is one.
pub fn other_python_error(name: &str) -> Option<&'static str> {
    Some(match name {
        "KeyError" => "`str` of a `KeyError` has quotes around its text",
        "OSError" | "IOError" | "FileNotFoundError" | "PermissionError" => {
            "an `OSError` takes two values for a number and its text"
        }

        "LookupError" | "ArithmeticError" | "ZeroDivisionError" | "OverflowError" | "AttributeError"
        | "NotImplementedError" | "StopIteration" | "AssertionError" | "TimeoutError" | "EOFError"
        | "UnicodeError" | "BaseException" | "SystemExit" | "KeyboardInterrupt" | "ImportError"
        | "NameError" | "MemoryError" | "RecursionError" | "ConnectionError" => {
            "only `ValueError`, `TypeError`, `IndexError` and `RuntimeError` can stand above one so far"
        }
        _ => return None,
    })
}
