mod timetable;

use timetable::{assign_rooms, show_rooms, show_topics, Talk};

fn main() {
    let talk = |title: &str, topic: &str, start, minutes| {
        Talk::new(title.to_owned(), topic.to_owned(), start, minutes)
    };
    let talks = [
        talk("Tables without tears", "data", 10 * 60, 45),
        talk("Welcome", "general", 9 * 60, 30),
        talk("Reading error messages", "tools", 9 * 60 + 30, 60),
        talk("A parser by hand", "tools", 9 * 60 + 30, 30),
        talk("Questions", "general", 10 * 60 + 45, 30),
    ];

    println!("{}\n", show_rooms(&assign_rooms(&talks)));
    println!("{}", show_topics(&talks));
}
