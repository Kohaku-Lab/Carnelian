use std::io;
use std::mem;

enum Align {
    Left,
    Right,
    Center,
}

struct Column {
    align: Align,
    limit: usize,
    width: usize,
}

type Cell = Vec<String>;
type Row = Vec<Cell>;

fn wrap(text: &str, limit: usize) -> Cell {
    let mut lines = Vec::new();
    let mut current = String::new();
    let mut used = 0;
    for word in text.split(' ').filter(|s| !s.is_empty()) {
        let len = word.chars().count();
        if used > 0 && used + 1 + len > limit {
            lines.push(mem::take(&mut current));
            used = 0;
        }
        if used > 0 {
            current.push(' ');
            used += 1;
        }
        for ch in word.chars() {
            if used == limit {
                lines.push(mem::take(&mut current));
                used = 0;
            }
            current.push(ch);
            used += 1;
        }
    }
    lines.push(current);
    lines
}

impl Column {
    fn parse(spec: &str, index: usize) -> Result<(Self, &str), String> {
        let parts: Vec<_> = spec.split(':').collect();
        if parts.len() != 3 || parts[0].trim().is_empty() {
            return Err(format!("ERROR: invalid header spec at column {index}"));
        }
        let align = match parts[1] {
            "left" => Align::Left,
            "right" => Align::Right,
            "center" => Align::Center,
            _ => return Err(format!("ERROR: invalid alignment at column {index}")),
        };
        let limit = parts[2].parse::<usize>().ok().filter(|&n| n > 0)
            .ok_or_else(|| format!("ERROR: invalid width at column {index}"))?;
        Ok((Self { align, limit, width: 1 }, parts[0]))
    }

    fn cell(&mut self, text: &str) -> Cell {
        let lines = wrap(text, self.limit);
        for line in &lines {
            self.width = self.width.max(line.chars().count());
        }
        lines
    }
}

fn border(columns: &[Column], fill: &str) -> String {
    let mut line = String::from("+");
    for col in columns {
        line.push_str(&fill.repeat(col.width + 2));
        line.push('+');
    }
    line
}

fn print_row(columns: &[Column], row: &Row) {
    let height = row.iter().map(Vec::len).max().unwrap();
    for i in 0..height {
        print!("|");
        for (col, cell) in columns.iter().zip(row) {
            let text = cell.get(i).map(String::as_str).unwrap_or("");
            let w = col.width;
            match col.align {
                Align::Left => print!(" {text:<w$} |"),
                Align::Right => print!(" {text:>w$} |"),
                Align::Center => print!(" {text:^w$} |"),
            }
        }
        println!();
    }
}

fn table(input: &str) -> Result<(), String> {
    let mut lines = input.lines();
    let specs = lines.next().ok_or("ERROR: empty input")?;
    let mut columns = Vec::new();
    let mut header = Row::new();
    for (i, spec) in specs.split('\t').enumerate() {
        let (mut column, title) = Column::parse(spec, i + 1)?;
        header.push(column.cell(title));
        columns.push(column);
    }
    let mut rows = Vec::new();
    let expected = columns.len();
    for (i, line) in lines.enumerate() {
        let fields: Vec<_> = line.split('\t').collect();
        if fields.len() != expected {
            return Err(format!("ERROR line {}: expected {expected} columns, got {}", i + 2, fields.len()));
        }
        let row: Row = columns.iter_mut().zip(fields).map(|(c, s)| c.cell(s)).collect();
        rows.push(row);
    }
    let rule = border(&columns, "-");
    println!("{rule}");
    print_row(&columns, &header);
    println!("{}", border(&columns, "="));
    for row in &rows {
        print_row(&columns, row);
        println!("{rule}");
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let input = io::read_to_string(io::stdin())?;
    if let Err(error) = table(&input) {
        println!("{error}");
    }
    Ok(())
}
