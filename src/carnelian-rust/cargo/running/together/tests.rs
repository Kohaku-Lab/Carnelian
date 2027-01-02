use std::collections::BTreeSet;
use std::path::Path;

use crate::cargo::running::together::exceptions::in_folders;
use crate::cargo::running::together::owners::Places;
use crate::cargo::running::together::paths::norm_path;
use crate::cargo::{Crates, Shared};
use crate::program::Program;
use crate::source::SourceFile;
use crate::types::Type;

/// Checks these files, which know of each other, and tells each what the others make of its classes.
fn project(files: &[(&str, &str)]) -> Vec<Program> {
    let mut crates = Crates::of(Path::new(""));
    for (name, text) in files {
        crates.files.opened.insert(name.into(), text.to_string());
    }

    let mut shared = Shared::default();
    let mut all = Vec::new();
    for (name, text) in files {
        let file = SourceFile::new(name.to_string(), text);
        let Ok(program) = crate::program(&file, &mut crates) else { panic!("{name} is wrong") };
        shared.note_program(&program, Path::new(name));
        all.push((file, program));
    }

    let told = |(file, mut program): (SourceFile, Program)| {
        assert!(shared.lower_module(&mut program, &file, false).is_ok(), "{}", file.name);
        program
    };
    all.into_iter().map(told).collect()
}

/// The classes that have others below them, as a file calls them.
fn parents(program: &Program) -> Vec<&str> {
    program.parents.iter().map(String::as_str).collect()
}

/// A class that others may be a kind of, and one that nobody is.
const ANIMALS: &str = "class Animal:\n    hp: int\n\nclass Stone:\n    kg: int\n";
/// A class below that of another file.
const DOGS: &str = "from .animals import Animal\n\nclass Dog(Animal):\n    tricks: int\n";
/// A function in a folder further in, which knows nothing of dogs.
const FEED: &str = "from ..animals import Animal\n\ndef feed(a: Animal) -> int:\n    return a.hp\n";

/// A file that gives a dog to it.
const HOME: &str = "from .dogs import Dog\nfrom .far.feed import feed\n\n\
                    def main():\n    print(feed(Dog(1, 2)))\n";

#[test]
fn every_file_knows_which_classes_have_others_below_them() {
    let mut all = vec![("animals.crn", ANIMALS), ("dogs.crn", DOGS), ("far/feed.crn", FEED)];
    // Nobody has a dog where an animal is named.
    assert!(project(&all).iter().all(|one| one.parents.is_empty()));

    all.push(("home.crn", HOME));
    let found = project(&all);

    assert_eq!(parents(&found[0]), ["Animal"]);
    assert_eq!(parents(&found[1]), ["super::animals::Animal"]);
    // From a folder further in, the path begins one step further out.
    let [far] = parents(&found[2])[..] else { panic!("{:?}", found[2].parents) };
    assert_eq!(far.strip_prefix("super::"), Some("super::animals::Animal"));
}

#[test]
fn only_classes_between_others_and_their_kinds_count() {
    let puppies =
        "from .animals import Animal\nfrom .dogs import Dog\n\nclass Puppy(Dog):\n    age: int\n\n\
                   def name(one: Animal) -> int:\n    return one.hp\n\n\
                   def play(one: Dog) -> int:\n    return name(one)\n\n\
                   def both(one: Puppy) -> int:\n    return play(one)\n";
    let found = project(&[("animals.crn", ANIMALS), ("dogs.crn", DOGS), ("puppies.crn", puppies)]);
    assert_eq!(parents(&found[1]), ["Dog", "super::animals::Animal"]);

    let one = "class _Base:\n    hp: int\n\nclass Leaf(_Base):\n    size: int\n\n\
               def add(one: Leaf) -> int:\n    all: list[_Base] = [one]\n    return len(all)\n";
    assert_eq!(parents(&project(&[("one.crn", one)])[0]), ["_Base"]);
}

#[test]
fn nothing_is_below_a_class_that_nobody_is_a_kind_of() {
    let found = project(&[("animals.crn", ANIMALS), ("far/feed.crn", FEED)]);
    assert!(found.iter().all(|one| one.parents.is_empty()));

    let wrong = "class Late(Exception):\n    by: int\n";
    assert!(project(&[("wrong.crn", wrong)])[0].parents.is_empty());
}

#[test]
fn what_stands_right_in_a_place_is_of_that_very_class() {
    let family = "class Animal:\n    hp: int\n\nclass Dog(Animal):\n    tricks: int\n\n\
                  class Home:\n    pet: Animal\n    last: Animal | None\n    own_pet: own Animal\n    dog: Dog\n\n\
                  def move(mutable home: Home):\n    home.pet = home.dog\n";
    let program = project(&[("family.crn", family)]).remove(0);
    let home = program.classes.iter().find(|one| one.name.path == "Home").unwrap();

    let open = home.fields.iter().filter(|one| program.has_kinds(&one.ty));
    let open: BTreeSet<&str> = open.map(|one| one.name.as_str()).collect();
    assert_eq!(open, ["last", "pet"].into());
    assert!(!program.has_kinds(&Type::Int));
}

/// The files that are compiled with this one, by their names.
fn with(files: &[&str], one: &str) -> Vec<String> {
    let together = in_folders(files.iter().map(Path::new));
    let found = together.iter().find(|(file, _)| file.ends_with(one));
    let Some((_, near)) = found else { panic!("{one} is not there") };

    let names = near.iter().map(|file| file.file_stem().unwrap().to_string_lossy().into_owned());
    names.collect()
}

/// Where the file `here` finds what these `users` share, by its name.
fn owner(places: &Places, here: &str, users: &[&str]) -> String {
    let users = users.iter().map(|one| norm_path(Path::new(one))).collect();
    let found = places.owner(&norm_path(Path::new(here)), &users).expect("the files are known");
    found.file_stem().unwrap().to_string_lossy().into_owned()
}

#[test]
fn what_files_share_stands_where_each_of_them_finds_it() {
    let files = ["p/a/one.crn", "p/a/two.crn", "p/b/far.crn", "p/c/user.crn"];
    let uses = files.iter().map(|one| {
        let used = (*one == "p/c/user.crn").then(|| norm_path(Path::new("p/a/two.crn")));
        (norm_path(Path::new(one)), used.into_iter().collect())
    });
    let places = Places::of(uses.collect(), &in_folders(files.iter().map(Path::new)));

    // Files that have nothing to do with each other each keep their own, in one folder, too.
    assert_eq!(owner(&places, "p/b/far.crn", &["p/a/one.crn", "p/b/far.crn"]), "far");
    assert_eq!(owner(&places, "p/a/one.crn", &["p/a/one.crn", "p/b/far.crn"]), "one");
    assert_eq!(owner(&places, "p/a/two.crn", &["p/a/one.crn", "p/a/two.crn"]), "two");

    // Who uses a file finds what is there, and not the other way.
    assert_eq!(owner(&places, "p/c/user.crn", &["p/a/two.crn", "p/c/user.crn"]), "two");
    assert_eq!(owner(&places, "p/a/two.crn", &["p/a/two.crn", "p/c/user.crn"]), "two");
}

#[test]
fn only_who_uses_two_files_brings_them_together() {
    let joined = |user: &str| {
        let files = ["p/a/one.crn", "p/b/two.crn", "p/c/base.crn", "p/d/top.crn"];
        let uses = files.iter().map(|one| {
            let used: &[&str] = match *one {
                "p/a/one.crn" | "p/b/two.crn" => &["p/c/base.crn"],
                one if one == user => &["p/a/one.crn", "p/b/two.crn"],
                _ => &[],
            };
            (norm_path(Path::new(one)), used.iter().map(|one| norm_path(Path::new(one))).collect())
        });
        Places::of(uses.collect(), &in_folders(files.iter().map(Path::new)))
    };

    let both = ["p/a/one.crn", "p/b/two.crn"];
    assert_eq!(owner(&joined(""), "p/b/two.crn", &both), "two");
    assert_eq!(owner(&joined("p/d/top.crn"), "p/b/two.crn", &both), "one");
    let all = [both[0], both[1], "p/c/base.crn"];
    assert_eq!(owner(&joined("p/d/top.crn"), "p/b/two.crn", &all), "base");
}

#[test]
fn folders_inside_of_one_do_not_meet_there() {
    let files = ["p/a/x.crn", "p/a/y.crn", "p/a/x/one.crn", "p/a/y/two.crn"];
    let uses = files.iter().map(|one| (norm_path(Path::new(one)), Default::default()));
    let places = Places::of(uses.collect(), &in_folders(files.iter().map(Path::new)));

    let both = ["p/a/x/one.crn", "p/a/y/two.crn"];
    assert_eq!(owner(&places, "p/a/y/two.crn", &both), "two");

    // Nothing leads from one of them to the other, and something does from the folder around it.
    let path = |here: &str, there: &str| {
        places.path(&norm_path(Path::new(here)), &norm_path(Path::new(there)))
    };
    assert!(path("p/a/y/two.crn", "p/a/x/one.crn").is_err());
    assert_eq!(path("p/a/x.crn", "p/a/y/two.crn").unwrap(), "super::y::two");
}

#[test]
fn a_folder_comes_along_with_the_file_of_its_name_and_never_the_other_way() {
    let files = ["p/top.crn", "p/a.crn", "p/a/b.crn", "p/a/b/c.crn", "p/far/d.crn", "p/far/e.crn"];
    assert_eq!(with(&files, "p/top.crn"), ["c", "b", "a", "top"]);
    assert_eq!(with(&files, "p/a/b.crn"), ["c", "b"]);
    assert_eq!(with(&files, "p/a/b/c.crn"), ["c"]);

    // Who includes this one is for the project to say.
    assert_eq!(with(&files, "p/far/d.crn"), ["d", "e"]);
}
