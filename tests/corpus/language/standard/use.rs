use made::*;
use std::path::PathBuf;
use std::time::Duration;

fn main() {
    let folder = std::env::temp_dir().join(format!("carnelian-standard-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("lines.txt");
    let text = path.to_str().unwrap();

    let lines = ["one".to_owned(), "".to_owned(), "three".to_owned()];
    write_lines(&path, &lines).unwrap();
    println!("{:?}", std::fs::read_to_string(&path).unwrap());
    println!("{:?} {}", long_lines(text, 5).unwrap(), count(text));
    println!("{:?} {}", whole(&path).unwrap(), count("not/there"));
    println!("{}", lines_of("not/there").is_err());
    println!("{}", inside(folder.to_str().unwrap(), "lines.txt"));

    // A writer of Rust is as good as any other.
    let mut out: Vec<u8> = Vec::new();
    add(&mut out, "kept").unwrap();
    println!("{out:?}");

    let more = folder.join("more.txt");
    appended(more.to_str().unwrap(), "a").unwrap();
    appended(more.to_str().unwrap(), "b").unwrap();
    println!("{}", std::fs::read_to_string(&more).unwrap());
    println!("{}", says_its_version("cargo", &["--offline".to_owned()]).unwrap());
    println!("{}", says_its_version("no such tool", &[]).is_err());

    println!("{} {}", files(folder.to_str().unwrap()).unwrap(), path.exists());
    std::fs::remove_dir(&folder).unwrap();

    println!("{}", tallied(&["a".to_owned(), "b".to_owned(), "a".to_owned()]));
    println!("{}", before_and_after());
    println!("{} {}", waited(&Duration::from_millis(1500)), waited(&Duration::from_secs(1)));
    println!("{}", inside("no", PathBuf::from("such.txt").to_str().unwrap()));
}
