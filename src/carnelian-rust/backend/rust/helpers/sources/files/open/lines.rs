//! The lines of an open file.

/// Each line that is left, with `\n` for its line end.
pub fn lines<F: std::io::BufRead>(file: &mut F) -> Lines<'_, F> {
    Lines { file, plain: 0 }
}

/// A file borrowed up to the end of each line returned.
pub struct Lines<'a, F> {
    file: &'a mut F,
    /// Bytes of complete LF lines in the current buffer.
    plain: usize,
}

impl<F: std::io::BufRead> Iterator for Lines<'_, F> {
    type Item = std::io::Result<String>;

    /// The next line, the end of the file, or the error that stopped the read.
    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        if self.plain == 0 {
            return self.line().transpose();
        }

        let mut line = String::new();
        match self.file.read_line(&mut line) {
            Ok(count) => {
                self.plain -= count;
                Some(Ok(line))
            }
            Err(error) => {
                self.plain = 0;
                Some(Err(error))
            }
        }
    }
}

impl<F: std::io::BufRead> Lines<'_, F> {
    /// Takes just one line, even if the following line is already in the buffer.
    fn line(&mut self) -> std::io::Result<Option<String>> {
        let mut bytes = Vec::new();
        loop {
            let block = match self.file.fill_buf() {
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                other => other?,
            };
            if block.is_empty() {
                if bytes.is_empty() {
                    return Ok(None);
                }
                break;
            }

            let prefix = if block.contains(&b'\r') {
                block.split(|&b| b == b'\r').next().unwrap_or_default()
            } else {
                block
            };
            self.plain = prefix.iter().rposition(|&b| b == b'\n').map_or(0, |at| at + 1);
            if self.plain > 0 {
                self.plain -= self.file.read_until(b'\n', &mut bytes)?;
                break;
            }

            let count = prefix.len();
            if count < block.len() {
                bytes.extend_from_slice(&block[..=count]);
                *bytes.last_mut().unwrap() = b'\n';
                self.file.consume(count + 1);
                self.after_cr()?;
                break;
            }
            bytes.extend_from_slice(block);
            self.file.consume(count);
        }

        String::from_utf8(bytes)
            .map(Some)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e.utf8_error()))
    }

    /// The LF of a CRLF pair may begin the next buffer.
    fn after_cr(&mut self) -> std::io::Result<()> {
        loop {
            let block = match self.file.fill_buf() {
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                other => other?,
            };
            if block.first() == Some(&b'\n') {
                self.file.consume(1);
            }
            return Ok(());
        }
    }
}
