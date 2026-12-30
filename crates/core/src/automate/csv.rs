//! Reading a table of data sets from a CSV file.

/// The first row names the variables; every other row is a data set.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Table {
    pub header: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

/// Splits `text` into rows of cells. Cells may be in quotation marks (`""`
/// inside them is one quotation mark) and may hold commas and line breaks.
/// The separator is the comma, semicolon or tab that the first line uses
/// most. A leading byte-order mark and blank lines are ignored.
pub fn parse_csv(text: &str) -> Result<Table, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let first = text.lines().next().unwrap_or("");
    let count = |c| first.matches(c).count();
    let sep = [',', ';', '\t']
        .into_iter()
        .max_by_key(|c| (count(*c), *c == ','))
        .unwrap_or(',');
    let mut rows: Vec<Vec<String>> = Vec::new();
    let (mut row, mut cell) = (Vec::new(), String::new());
    let (mut quoted, mut was_quoted) = (false, false);
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                chars.next();
                cell.push('"');
            }
            '"' if quoted => quoted = false,
            '"' if cell.is_empty() && !was_quoted => (quoted, was_quoted) = (true, true),
            c if c == sep && !quoted => {
                row.push(std::mem::take(&mut cell));
                was_quoted = false;
            }
            '\r' if !quoted => {}
            '\n' if !quoted => {
                row.push(std::mem::take(&mut cell));
                was_quoted = false;
                rows.push(std::mem::take(&mut row));
            }
            c => cell.push(c),
        }
    }
    if quoted {
        return Err("a quotation mark in the file is never closed".to_owned());
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    rows.retain(|r| r.iter().any(|c| !c.trim().is_empty()));
    let mut rows = rows.into_iter();
    let header: Vec<String> = rows
        .next()
        .ok_or("the file is empty")?
        .into_iter()
        .map(|h| h.trim().to_owned())
        .collect();
    if header.iter().any(String::is_empty) {
        return Err("every column needs a name in the first row".to_owned());
    }
    Ok(Table {
        header,
        rows: rows.collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_quotes_separators_and_line_breaks() {
        let t = parse_csv(
            "\u{feff}name;note\r\nAnna;\"say \"\"hi\"\"; ok\"\r\n\r\nBen;\"two\nlines\"\r\n",
        )
        .unwrap_or_default();
        assert_eq!(t.header, ["name", "note"]);
        assert_eq!(t.rows[0], ["Anna", "say \"hi\"; ok"]);
        assert_eq!(t.rows[1], ["Ben", "two\nlines"]);
        assert_eq!(t.rows.len(), 2);
    }

    #[test]
    fn refuses_what_it_cannot_read() {
        assert!(parse_csv("").is_err());
        assert!(parse_csv("a,b\n\"open,1\n").is_err());
        assert!(parse_csv("a,,c\n1,2,3\n").is_err());
    }
}
