//! Mapping a CSV header to public fields and reading a typed row.

use std::borrow::Cow;
use std::collections::HashMap;

use super::reader::{Cell, CsvError, CsvReader};

/// An object read from one row in a CSV document.
pub trait FromCsv: Sized {
    /// Public field names and whether their columns are required.
    const COLUMNS: &'static [(&'static str, bool)];

    /// Constructs an object from the current row.
    fn from_csv(row: &CsvRow<'_>) -> Result<Self, CsvError>;
}

/// The current fields indexed in declaration order.
pub struct CsvRow<'a> {
    cells: &'a [Cell<'a>],
    columns: &'a [Option<usize>],
    names: &'static [(&'static str, bool)],
}

impl CsvReader<'_> {
    /// Matches columns once and converts each row directly to an object.
    pub fn parse<T: FromCsv>(mut self, allow_extra: bool) -> Result<Vec<T>, CsvError> {
        self.row()?;
        if self.cells.is_empty() {
            return Err((1, 1, "missing CSV header".into()));
        }
        let columns = self.header::<T>(allow_extra)?;
        let width = self.cells.len();

        let mut result = Vec::new();
        while let Some(end) = self.row()? {
            if self.cells.is_empty() {
                if width != 1 {
                    continue;
                }

                self.cells.push(Cell { text: "", quote: None, line: end.0, column: 1 });
            }

            if self.cells.len() != width {
                let count = self.cells.len();
                let (line, column) = self.cells.get(width).map_or(end, |c| (c.line, c.column));
                return Err((line, column, format!("expected {width} fields, got {count}")));
            }

            let row = CsvRow { cells: &self.cells, columns: &columns, names: T::COLUMNS };
            result.push(T::from_csv(&row)?);
        }
        Ok(result)
    }

    /// Locates each field and checks the header even when there are no data rows.
    fn header<T: FromCsv>(&self, allow_extra: bool) -> Result<Vec<Option<usize>>, CsvError> {
        let mut header = HashMap::new();
        for (i, cell) in self.cells.iter().enumerate() {
            if header.insert(cell.value(), i).is_some() {
                let message = format!("duplicate column {}", cell.value());
                return Err((cell.line, cell.column, message));
            }
        }

        let mut columns = Vec::with_capacity(T::COLUMNS.len());
        for &(name, required) in T::COLUMNS {
            let at = header.remove(name);
            if required && at.is_none() {
                return Err((1, 1, format!("missing required column {name}")));
            }
            columns.push(at);
        }

        if !allow_extra {
            if let Some(&at) = header.values().min() {
                let cell = &self.cells[at];
                let message = format!("unexpected column {}", cell.value());
                return Err((cell.line, cell.column, message));
            }
        }
        Ok(columns)
    }
}

impl CsvRow<'_> {
    /// Reads a field from a required column.
    pub fn get<T: FromCell>(&self, field: usize) -> Result<T, CsvError> {
        let cell = &self.cells[self.columns[field].unwrap()];
        T::parse(cell.value(), cell.quote.is_some()).map_err(|ty| {
            let name = self.names[field].0;
            let message = format!("{name}: expected {ty}, got {:?}", cell.value());
            (cell.line, cell.column, message)
        })
    }

    /// Uses the default only for an absent column.
    pub fn get_or<T: FromCell>(
        &self,
        field: usize,
        default: impl FnOnce() -> T,
    ) -> Result<T, CsvError> {
        match self.columns[field] {
            Some(_) => self.get(field),
            None => Ok(default()),
        }
    }
}

/// A scalar read from a CSV field.
pub trait FromCell: Sized {
    /// Whether a quoted empty field has a value.
    const TEXT: bool = false;

    /// Parses the field or returns the expected type name.
    fn parse(text: Cow<'_, str>, quoted: bool) -> Result<Self, &'static str>;
}

impl FromCell for String {
    const TEXT: bool = true;

    /// Preserves all whitespace in a text field.
    fn parse(text: Cow<'_, str>, _: bool) -> Result<Self, &'static str> {
        Ok(text.into_owned())
    }
}

impl FromCell for i64 {
    /// Reads an integer in decimal notation.
    fn parse(text: Cow<'_, str>, _: bool) -> Result<Self, &'static str> {
        text.trim().parse().map_err(|_| "int")
    }
}

#[cfg(feature = "bigint")]
impl FromCell for crate::bigint::BigInt {
    /// Reads a decimal integer of arbitrary size.
    fn parse(text: Cow<'_, str>, _: bool) -> Result<Self, &'static str> {
        crate::bigint::parse(text.trim()).ok_or("bigint")
    }
}

impl FromCell for f64 {
    /// Reads a decimal number or an exponent.
    fn parse(text: Cow<'_, str>, _: bool) -> Result<Self, &'static str> {
        text.trim().parse().map_err(|_| "float")
    }
}

impl FromCell for bool {
    /// Reads true and false without regard to case.
    fn parse(text: Cow<'_, str>, _: bool) -> Result<Self, &'static str> {
        let word = text.trim();
        if word.eq_ignore_ascii_case("true") {
            Ok(true)
        } else if word.eq_ignore_ascii_case("false") {
            Ok(false)
        } else {
            Err("bool")
        }
    }
}

impl<T: FromCell> FromCell for Option<T> {
    /// An empty field is None, except for quoted empty text.
    fn parse(text: Cow<'_, str>, quoted: bool) -> Result<Self, &'static str> {
        if text.is_empty() && !(quoted && T::TEXT) {
            Ok(None)
        } else {
            T::parse(text, quoted).map(Some)
        }
    }
}
