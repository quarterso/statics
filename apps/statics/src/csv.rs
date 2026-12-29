//! A small CSV reader for BOM and PLM exports (RFC 4180 plus what Excel and PLM
//! tools actually write): a UTF-8 byte order mark, CRLF, quoted fields with
//! doubled quotes and line breaks, and a comma, semicolon or tab delimiter
//! picked from the header line. No external crate, so the workspace stays on
//! serde and serde_json only.

/// A parse failure, with the 1-based line where the bad field started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CsvError {
    pub line: usize,
    pub message: String,
}

/// One record and the 1-based line it started on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub line: usize,
    pub fields: Vec<String>,
}

/// Header names of the column that a BOM is matched by, as lowercase letters and digits.
const KEYS: [&str; 18] = ["partnumber", "partno", "pn", "part", "partnum", "partid", "itemnumber", "componentnumber", "number", "designator", "designators", "reference", "references", "refdes", "ref", "refs", "referencedesignator", "referencedesignators"];

/// The text of a parts list. UTF-16 with its mark, as Excel saves "Unicode Text", is decoded; one that ends inside a
/// character or holds what is no text is refused. Any other file is read as UTF-8, and what is not UTF-8 becomes U+FFFD,
/// which a comparison names as not checked.
pub fn text_of(name: &str, bytes: Vec<u8>) -> Result<String, String> {
    if bytes.starts_with(&[0xff, 0xfe]) || bytes.starts_with(&[0xfe, 0xff]) {
        return quarter_report::text_of(name, bytes);
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// The delimiter of the header line, when one of the first ten lines names a part column: what stands in the rows under it
/// does not count. Otherwise the delimiter that splits some line of the first ten into the most fields, counting only
/// characters outside quotes. Looking past the first line matters: PLM exports often start with a title line. Comma wins
/// ties.
pub fn sniff_delimiter(text: &str) -> char {
    for line in text.trim_start_matches('\u{feff}').lines().filter(|l| !l.trim().is_empty()).take(10) {
        let mut header: Option<(char, usize)> = None;
        for d in [',', ';', '\t'] {
            let mut in_quotes = false;
            let cells: Vec<&str> = line.split(|c: char| {
                in_quotes ^= c == '"';
                c == d && !in_quotes
            }).collect();
            let named = cells.iter().any(|cell| {
                let name: String = cell.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect();
                KEYS.contains(&name.as_str())
            });
            if named && cells.len() > 1 && header.is_none_or(|(_, n)| cells.len() > n) {
                header = Some((d, cells.len()));
            }
        }
        if let Some((d, _)) = header {
            return d;
        }
    }
    let mut best = (',', 0usize);
    for line in text.lines().filter(|l| !l.trim().is_empty()).take(10) {
        for d in [',', ';', '\t'] {
            let mut in_quotes = false;
            let mut n = 0;
            for c in line.chars() {
                if c == '"' {
                    in_quotes = !in_quotes;
                } else if c == d && !in_quotes {
                    n += 1;
                }
            }
            if n > best.1 {
                best = (d, n);
            }
        }
    }
    best.0
}

/// Parse the whole text. Blank lines are dropped; every other record is kept,
/// even if it has a different number of fields than the header.
pub fn parse(text: &str) -> Result<Vec<Record>, CsvError> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let delim = sniff_delimiter(text);
    let mut out = Vec::new();
    let mut fields: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut quoted_start_line = 0;
    let mut line = 1;
    let mut record_line = 1;
    let mut chars = text.chars().peekable();

    fn end_record(out: &mut Vec<Record>, fields: &mut Vec<String>, field: &mut String, record_line: usize) {
        fields.push(std::mem::take(field));
        let blank = fields.iter().all(|f| f.trim().is_empty());
        let taken = std::mem::take(fields);
        if !blank {
            out.push(Record { line: record_line, fields: taken });
        }
    }

    while let Some(c) = chars.next() {
        if in_quotes {
            match c {
                '"' if chars.peek() == Some(&'"') => {
                    chars.next();
                    field.push('"');
                }
                '"' => in_quotes = false,
                '\n' => {
                    line += 1;
                    field.push('\n');
                }
                '\r' => {
                    if chars.peek() != Some(&'\n') {
                        line += 1;
                        field.push('\n');
                    }
                }
                _ => field.push(c),
            }
            continue;
        }
        match c {
            '"' if field.trim().is_empty() => {
                // A quote opens a quoted field only at its start (spaces allowed before it).
                field.clear();
                in_quotes = true;
                quoted_start_line = line;
            }
            c if c == delim => fields.push(std::mem::take(&mut field)),
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                end_record(&mut out, &mut fields, &mut field, record_line);
                line += 1;
                record_line = line;
            }
            '\n' => {
                end_record(&mut out, &mut fields, &mut field, record_line);
                line += 1;
                record_line = line;
            }
            _ => field.push(c),
        }
    }
    if in_quotes {
        return Err(CsvError {
            line: quoted_start_line,
            message: format!("a quoted field that starts on line {quoted_start_line} is never closed"),
        });
    }
    if !field.is_empty() || !fields.is_empty() {
        end_record(&mut out, &mut fields, &mut field, record_line);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(text: &str) -> Vec<Vec<String>> {
        parse(text).unwrap().into_iter().map(|r| r.fields).collect()
    }

    #[test]
    fn quotes_crlf_and_bom() {
        let t = "\u{feff}PN,Desc\r\n100,\"Bracket, \"\"L\"\" shape\"\r\n\r\n200,\"two\nlines\"\r\n";
        assert_eq!(
            rows(t),
            vec![
                vec!["PN".to_string(), "Desc".into()],
                vec!["100".into(), "Bracket, \"L\" shape".into()],
                vec!["200".into(), "two\nlines".into()],
            ]
        );
        let recs = parse(t).unwrap();
        assert_eq!(recs[2].line, 4);
    }

    #[test]
    fn semicolon_and_tab_are_sniffed() {
        assert_eq!(rows("a;b;c\n1;2,5;3\n")[1], vec!["1", "2,5", "3"]);
        assert_eq!(rows("a\tb\n1\t2\n")[1], vec!["1", "2"]);
        assert_eq!(sniff_delimiter("\"a;b\",c\n"), ',');
        assert_eq!(sniff_delimiter("Title line\nPN;Qty;Rev\n"), ';');
    }

    /// QA 23 December: a comma file was split by the semicolons of one description, and then had no part number column.
    #[test]
    fn the_header_line_says_the_delimiter() {
        let t = "Part Number,Qty,Description\nP1,1,M3;8mm;A2;zinc\n";
        assert_eq!(sniff_delimiter(t), ',');
        assert_eq!(rows(t)[1], vec!["P1", "1", "M3;8mm;A2;zinc"]);
        assert_eq!(sniff_delimiter("Export, of, a, day\n\"P/N\";Qty\n1;2\n"), ';');
        assert_eq!(sniff_delimiter("Reference\tValue\nR1\t1,2,3,4\n"), '\t');
    }

    #[test]
    fn unclosed_quote_is_an_error_with_its_line() {
        let e = parse("a,b\n1,\"open\n2,3\n").unwrap_err();
        assert_eq!(e.line, 2);
    }

    #[test]
    fn last_line_without_newline() {
        assert_eq!(rows("a,b\n1,2"), vec![vec!["a", "b"], vec!["1", "2"]]);
    }
}
