include!(concat!(env!("OUT_DIR"), "/carnelian.rs"));

pub mod synthwave {
    include!(concat!(env!("OUT_DIR"), "/synthwave/carnelian.rs"));
}

fn main() {
    app::main().unwrap_or_else(|error| {
        eprintln!("{error}");
        std::process::exit(1);
    });
}
