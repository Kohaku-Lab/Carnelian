use made::*;

fn main() {
    let folder = std::env::temp_dir().join(format!("carnelian-opening-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let (path, other) = (folder.join("words.txt"), folder.join("other.txt"));
    let (text, copy) = (path.to_str().unwrap(), other.to_str().unwrap());
    let said = |path: &std::path::Path| std::fs::read_to_string(path).unwrap();

    save(text, &["fig".to_owned(), "banana".to_owned(), "kiwi".to_owned()]).unwrap();
    more(text, "end").unwrap();
    println!("{:?} {}", said(&path), total(text).unwrap());
    println!("{} {}", first_long(text, 5).unwrap(), first_long(text, 9).unwrap());

    copied(text, copy).unwrap();
    println!("{:?} {}", said(&other), two_parts(copy).unwrap());
    println!("{:?} {:?}", tried(text), tried("not/there"));
    println!("{:?} {:?}", found(text, copy, "banana"), said(&other));
    println!("{} {}", found(text, copy, "none"), found(text, "not/there", "fig"));
    println!("{} {}", twice(text).unwrap(), twice("not/there").unwrap());

    // Every kind of line end is one, as in Python.
    std::fs::write(&path, "a\r\nb\rc\n\nd").unwrap();
    println!("{:?} {} {}", tried(text), total(text).unwrap(), twice(text).unwrap());

    by_rust(&path).unwrap();
    filled(&path, &["x".to_owned(), "y".to_owned()]).unwrap();
    println!("{:?}", said(&path));

    println!("{} {}", more("not/there", "x").unwrap_err(), save("not/there", &[]).is_err());
    println!("{} {}", full(text), full("not/there"));
    std::fs::write(&path, [0xff]).unwrap();
    println!("{} {}", total(text).is_err(), tried(text));
    std::fs::remove_dir_all(&folder).unwrap();
}
