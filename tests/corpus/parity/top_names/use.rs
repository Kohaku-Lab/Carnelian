fn main() {
    for line in std::io::stdin().lines() {
        let line = line.unwrap();
        let mut words = line.split(' ');

        let limit = words.next().unwrap().parse().unwrap();
        let users: Vec<made::User> = words
            .map(|user| {
                let fields: Vec<&str> = user.split(',').collect();
                made::User::new(fields[0].to_owned(), fields[1].parse().unwrap(), fields[2] == "1")
            })
            .collect();

        println!("{}", made::top_names(&users, limit).join(" "));
    }
}
