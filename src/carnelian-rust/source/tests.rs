use super::{Place, SourceFile};

#[test]
fn a_place_counts_characters_and_not_bytes() {
    let file = SourceFile::new("a.crn", "x = 1\n名字 = y\n");
    let y = file.text.find('y').unwrap();

    assert_eq!(file.place(y), Place { line: 2, column: 6 });
    assert_eq!(file.line(2), "名字 = y");
}

#[test]
fn the_end_of_the_file_is_a_place() {
    let file = SourceFile::new("a.crn", "x\n");

    assert_eq!(file.place(2), Place { line: 2, column: 1 });
    assert_eq!(file.line(2), "");
    assert_eq!(SourceFile::new("a.crn", "").place(0), Place { line: 1, column: 1 });
}

#[test]
fn windows_line_ends_change_no_position() {
    let file = SourceFile::new("a.crn", "\u{feff}a\r\nbc\r\n");

    assert_eq!(file.text, "a\nbc\n");
    assert_eq!(file.place(3), Place { line: 2, column: 2 });
}
