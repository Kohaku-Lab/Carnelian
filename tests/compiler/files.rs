//! Multi-file corpus cases, including cross-file class inheritance and `eject`.

use std::fs;
use std::path::Path;
use std::process::Command;

use carnelian::source::SourceFile;

/// Reads a file with Unix line endings.
fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap().replace("\r\n", "\n")
}

/// Runs a command in a test project and returns stdout.
fn output(folder: &Path, command: &str, args: &[&str]) -> String {
    let ran = Command::new(command)
        .args(args)
        .current_dir(folder)
        .env("CARGO_TARGET_DIR", folder.join("target"))
        .output()
        .unwrap();
    assert!(ran.status.success(), "{args:?}: {}", String::from_utf8_lossy(&ran.stderr));
    String::from_utf8(ran.stdout).unwrap().replace("\r\n", "\n")
}

/// Sets up a Cargo project copying `.crn` fixtures from `case` into `folder/src`.
fn setup_project(folder: &Path, case: &Path) {
    let src = folder.join("src");
    let _ = fs::remove_dir_all(&src);
    fs::create_dir_all(src.join("pets")).unwrap();

    let root = env!("CARGO_MANIFEST_DIR");
    let std_path = Path::new(root).join("src/carnelian-std");
    let manifest = format!(
        "[package]\nname = \"cross_inherit\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\n\
         [workspace]\n\n[dependencies]\ncarnelian-std = {{ path = {std_path:?}, features = [\"own\"] }}\n\n\
         [build-dependencies]\ncarnelian = {{ path = {root:?} }}\n"
    );
    fs::write(folder.join("Cargo.toml"), manifest).unwrap();
    fs::write(folder.join("build.rs"), "fn main() {\n    carnelian::build(\"src\");\n}\n").unwrap();

    let include =
        |path: &str| format!("include!(concat!(env!(\"OUT_DIR\"), \"/{path}carnelian.rs\"));\n");
    let main = format!("pub mod pets;\n{}fn main() {{ app::main() }}\n", include(""));
    fs::write(src.join("main.rs"), main).unwrap();
    fs::write(src.join("pets/mod.rs"), include("pets/")).unwrap();

    for rel in ["animals.crn", "pets/dogs.crn", "pets/puppies.crn", "app.crn"] {
        fs::copy(case.join(rel), src.join(rel)).unwrap();
    }
}

#[test]
fn runtime_type_tests_recognize_subclasses_declared_downstream() {
    let case = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus/files/instances");
    let actual = output(&case, env!("CARGO_BIN_EXE_carnelian"), &["run", "main.crn"]);
    assert_eq!(actual, "False True True\nFalse True True\n");
}

#[test]
fn what_another_file_hands_over_keeps_its_type() {
    let case = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus/files/own");
    let actual = output(&case, env!("CARGO_BIN_EXE_carnelian"), &["run", "main.crn"]);
    assert_eq!(actual, "2 10 2\n4 True\n7 7 14\n");
}

#[test]
fn a_class_can_be_a_kind_of_one_in_another_file_and_survives_eject() {
    let case = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus/files/inherit");
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("cross_inherit");
    setup_project(&folder, &case);
    let expected = read(&case.join("expected.txt"));

    let cli = |args: &[&str]| output(&folder, env!("CARGO_BIN_EXE_carnelian"), args);
    let run = || output(&folder, env!("CARGO"), &["run", "--offline", "--quiet"]);
    assert_eq!(cli(&["check", "src/app.crn"]), "");
    assert_eq!(cli(&["run", "src/app.crn"]), expected);
    assert_eq!(run(), expected);

    cli(&["eject"]);
    assert!(!read(&folder.join("Cargo.toml")).contains("build-dependencies"));
    let src = folder.join("src");
    assert!(read(&src.join("animals.rs")).contains("pub AnimalRef = AnyAnimalKind of Animal"));
    for (file, class) in [("dogs", "DogSelf of Dog"), ("puppies", "PuppyRef of Puppy")] {
        let rust = read(&src.join(format!("pets/{file}.rs")));
        assert!(!rust.contains("AnyAnimalKind of Animal"), "{rust}");
        assert!(rust.contains(&format!("kind! {{\n    {class}")), "{rust}");
        let above = "in super::super::animals::AnimalRef = super::super::animals::AnyAnimalKind";
        assert!(rust.contains(above), "{rust}");
    }

    for rel in ["animals.crn", "pets/dogs.crn", "pets/puppies.crn", "app.crn"] {
        fs::remove_file(src.join(rel)).unwrap();
    }
    assert_eq!(run(), expected);
}

#[test]
fn a_file_built_alone_has_the_trait_for_a_class_below_in_another_file() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("build_any_trait");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let manifest = "[package]\nname = \"nearby\"\nversion = \"0.0.0\"\n";
    fs::write(folder.join("Cargo.toml"), manifest).unwrap();

    fs::write(folder.join("animals.crn"), "class Animal:\n    name: str\n").unwrap();
    let dogs = "from .animals import Animal\n\nclass Dog(Animal):\n    pass\n\n\
                def one(dog: Dog) -> Animal:\n    return dog\n";
    fs::write(folder.join("dogs.crn"), dogs).unwrap();

    let rust = output(&folder, env!("CARGO_BIN_EXE_carnelian"), &["build", "animals.crn"]);
    assert!(rust.contains("pub AnimalRef = AnyAnimalKind of Animal"), "no trait in:\n{rust}");

    let sibling = Path::new(env!("CARGO_TARGET_TMPDIR")).join("build_sibling_any_trait");
    let _ = fs::remove_dir_all(&sibling);
    fs::create_dir_all(sibling.join("lib")).unwrap();
    fs::create_dir_all(sibling.join("pets")).unwrap();
    fs::write(sibling.join("Cargo.toml"), manifest).unwrap();
    fs::write(sibling.join("lib/animals.crn"), "class Animal:\n    name: str\n").unwrap();
    let far_dogs = "from ..lib.animals import Animal\n\nclass Dog(Animal):\n    pass\n\n\
                    def one(dog: Dog) -> Animal:\n    return dog\n";
    fs::write(sibling.join("pets/dogs.crn"), far_dogs).unwrap();

    let far_rust = output(&sibling, env!("CARGO_BIN_EXE_carnelian"), &["build", "lib/animals.crn"]);
    assert!(
        far_rust.contains("pub AnimalRef = AnyAnimalKind of Animal"),
        "no trait in:\n{far_rust}"
    );
}

#[test]
fn stand_in_pass_compiles_ancestor_of_trait_bearing_subclass() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("stand_in_inherit");
    let src = folder.join("src");
    let _ = fs::remove_dir_all(&src);
    fs::create_dir_all(&src).unwrap();

    let root = env!("CARGO_MANIFEST_DIR");
    let std_path = Path::new(root).join("src/carnelian-std");
    let manifest = format!(
        "[package]\nname = \"stand_in_inherit\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\n\
         [workspace]\n\n[dependencies]\n\
         carnelian-std = {{ path = {std_path:?}, features = [\"own\"] }}\n\n\
         [build-dependencies]\ncarnelian = {{ path = {root:?} }}\n"
    );
    fs::write(folder.join("Cargo.toml"), manifest).unwrap();
    fs::write(folder.join("build.rs"), "fn main() {\n    carnelian::build(\"src\");\n}\n").unwrap();

    let lib = "#[derive(Clone, Debug)]\npub struct Tag { pub id: i64 }\n\
               impl Tag { pub fn make(id: i64) -> Self { Self { id } } }\n\
               include!(concat!(env!(\"OUT_DIR\"), \"/carnelian.rs\"));\n";
    fs::write(src.join("lib.rs"), lib).unwrap();
    // The program is a crate of its own, which reads what a dog has from the class above. What puts a dog in
    // the place of an animal is only there, so a file says `any`.

    let main = [
        "use stand_in_inherit::{animals::AnimalRef, dogs::DogRef};\n\nfn main() {",
        "    stand_in_inherit::app::main();",
        "    let dog = DogRef::new(\"Fido\".to_owned());",
        "    dog.borrow_mut().animal.name.push('!');",
        "    let pet = AnimalRef::from(dog.clone());",
        "    println!(\"{} {}\", dog.borrow().animal.name, pet.borrow().name);\n}\n",
    ]
    .join("\n");
    fs::write(src.join("main.rs"), main).unwrap();

    fs::write(src.join("animals.crn"), "class Animal:\n    name: str\n").unwrap();
    let dogs = "from .animals import Animal\n\ntrait Bark:\n    def bark(self) -> str\n\n\
                class Dog(Animal, Bark):\n    def bark(self) -> str:\n        return self.name\n\n\
                def named(pet: any Animal) -> str:\n    return pet.name\n";
    fs::write(src.join("dogs.crn"), dogs).unwrap();
    let app = "from rust.crate import Tag\nfrom .dogs import Dog\n\n\
               def main():\n    t = Tag.make(7)\n    print(Dog(\"Rex\").bark(), t.id)\n";
    fs::write(src.join("app.crn"), app).unwrap();

    let ran = output(&folder, env!("CARGO"), &["run", "--offline", "--quiet"]);
    assert_eq!(ran, "Rex 7\nFido! Fido!\n");
}

#[test]
fn a_workspace_uses_only_the_dependencies_of_its_configured_target() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("platform");
    let config = folder.join(".cargo/config.toml");
    fs::create_dir_all(folder.join(".cargo")).unwrap();
    fs::create_dir_all(folder.join("tools/src")).unwrap();
    fs::create_dir_all(folder.join("shop/src")).unwrap();
    let members = "[workspace]\nmembers = [\"shop\", \"tools\"]\nresolver = \"2\"\n";
    fs::write(folder.join("Cargo.toml"), members).unwrap();

    let package = "[package]\nversion = \"0.0.0\"\nedition = \"2021\"\nname = ";
    fs::write(folder.join("tools/Cargo.toml"), format!("{package}\"tools\"\n")).unwrap();
    fs::write(folder.join("tools/src/lib.rs"), "pub fn size() -> i64 { 5 }").unwrap();
    let dep = "[target.'cfg(any(unix, windows))'.dependencies]\ntools = { path = \"../tools\" }";
    fs::write(folder.join("shop/Cargo.toml"), format!("{package}\"shop\"\n{dep}\n")).unwrap();
    fs::write(folder.join("shop/src/lib.rs"), "pub fn count() -> i64 { 2 }").unwrap();

    let name = folder.join("shop/src/app.crn").display().to_string();
    let ask = |body: &str| carnelian::compile(&SourceFile::new(name.clone(), body));
    let calls = "from rust.tools import size\n\ndef main():\n    print(size())\n";
    let own = "from rust.crate import count\n\ndef main():\n    print(count())\n";
    fs::write(&config, "[build]\ntarget = [\"host-tuple\"]\n").unwrap();
    ask(calls).unwrap();
    ask(own).unwrap();

    fs::write(&config, "[build]\ntarget = \"wasm32-unknown-unknown\"\n").unwrap();
    let problems = ask(calls).err().unwrap();
    assert!(problems[0].message.contains("cargo did not enable it"), "{problems:?}");
    fs::write(&config, "[build]\ntarget = [\"host-tuple\", \"wasm32-unknown-unknown\"]").unwrap();
    let problems = ask(calls).err().unwrap();
    assert!(problems[0].message.contains("choose one target"), "{problems:?}");
    fs::write(&config, "").unwrap();
    ask(calls).unwrap();
    ask(own).unwrap();
}
