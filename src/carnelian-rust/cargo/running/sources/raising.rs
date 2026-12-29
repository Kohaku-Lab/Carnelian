//! Calling a `main` that may raise an error. That ends the program like one that is stopped at.

    if let Err(error) = program::main() {
        let mut said = error.to_string();
        let mut cause = std::error::Error::source(&error);
        while let Some(one) = cause {
            said += &format!(": {one}");
            cause = one.source();
        }

        eprintln!("{said}");
        std::process::exit(1);
    }
