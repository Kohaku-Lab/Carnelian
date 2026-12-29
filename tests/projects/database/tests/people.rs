//! What Rust gets from the module.

use database::people::{is_wrong, told, Person};

fn people() -> Vec<Person> {
    let person = |name: &str, age| Person::new(name.to_owned(), age, None);
    vec![person("Cy", 45), person("Ann", 31), person("Bo", 17)]
}

#[test]
fn a_question_has_an_answer() {
    assert_eq!(told(&people()).unwrap(), "3 Cy ['Ann', 'Cy']");
}

#[test]
fn a_wrong_question_is_an_error() {
    assert!(is_wrong(&people()));
}
