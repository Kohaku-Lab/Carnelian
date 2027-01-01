//! Calling a `main` that may raise an error. That ends the program like one that is stopped at.

    /// What an error says, or its name if that is nothing.
    fn named(error: &dyn std::error::Error) -> String {
        let said = error.to_string();
        if !said.is_empty() {
            return said;
        }

        // One of several stands in brackets behind its name there.
        let shown = format!("{error:?}");
        let name = shown.split([' ', '"', ')']).next().unwrap_or_default();
        name.trim_end_matches('(').rsplit('(').next().unwrap_or_default().to_owned()
    }

    if let Err(error) = program::main() {
        let mut said = named(&error);
        let mut cause = std::error::Error::source(&error);
        while let Some(one) = cause {
            said += &format!(": {}", named(one));
            cause = one.source();
        }

        eprintln!("{said}");
        std::process::exit(1);
    }
