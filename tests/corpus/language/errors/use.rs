use std::error::Error;

fn main() {
    let folder = std::env::temp_dir().join(format!("carnelian-errors-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = |name: &str| folder.join(name).to_str().unwrap().to_owned();

    made::save(&path("port"), " 8_080\r\n").unwrap();
    made::save(&path("words"), "many").unwrap();
    println!("{:?}", made::save(&path("no/folder"), "").is_err());

    println!("{}", made::load_port(&path("port")).unwrap());
    let error = made::load_port(&path("words")).unwrap_err();
    println!("{error} | {}", error.source().is_none());
    let error = made::load_port(&path("missing")).unwrap_err();
    let is_io = error.source().unwrap().is::<std::io::Error>();
    println!("{error} | {is_io} | {}", matches!(error, made::LoadPortError::ConfigError(_)));

    let texts = |all: &[&str]| all.iter().map(|one| one.to_string()).collect::<Vec<_>>();
    println!("{:?}", made::numbers(&texts(&["1", "+2", "-3"])).unwrap());
    for wrong in ["", "1__0", "_1", "1_", "0x1", "1.0", "- 1", "9223372036854775808"] {
        println!("{}", made::numbers(&texts(&["1", wrong])).unwrap_err());
    }
    println!("{:?}", made::by_number(&texts(&["9", "10", "8"])).unwrap());
    println!("{}", made::by_number(&texts(&["9", "x"])).unwrap_err());

    println!("{} | {}", made::named("a").unwrap(), made::named("").unwrap_err());
    println!("{} | {}", made::BadCode::new(7), made::BadFlag::new(7, true));
    println!("{}", made::everything(&path("port"), "1.5").unwrap());
    for (first, second) in [("port", ""), ("words", "1"), ("missing", "1")] {
        println!("{:?}", made::everything(&path(first), second).unwrap_err().to_string());
    }
    println!("{} {}", made::never().unwrap_err(), made::whole(-2.9));

    std::panic::set_hook(Box::new(|why| {
        println!("{}", why.payload_as_str().unwrap())
    }));
    let words = path("words");
    println!("{}", std::panic::catch_unwind(|| made::port_or_stop(&words)).is_err());
    println!("{}", std::panic::catch_unwind(|| made::whole(1e19)).is_err());
    std::fs::remove_dir_all(&folder).unwrap();
}
