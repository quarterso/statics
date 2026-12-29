//! Read the parts of an ISO 10303-21 (STEP physical file) that do not need a
//! CAD kernel, and compare two revisions of one.
//!
//! What is read: the HEADER section (FILE_DESCRIPTION, FILE_NAME, FILE_SCHEMA
//! and any other header entity), the count of every entity type in the DATA
//! sections, and the named parts (PRODUCT and its PRODUCT_DEFINITION_FORMATION
//! versions). What is never read: geometry, topology, placement, colour, or
//! any attribute value outside those entities. A compare says so in
//! `not_checked`, every time.

use std::collections::{BTreeMap, BTreeSet};

use quarter_engine::{ExitCode, ReportError};
use serde::Serialize;
use serde_json::{json, Value};

/// One parameter of a STEP entity instance.
#[derive(Debug, Clone, PartialEq)]
pub enum Param {
    /// `$`
    Null,
    /// `*`
    Derived,
    /// An integer or real, as written.
    Number(String),
    /// A string, with its `''` and `\X2\` escapes decoded.
    Str(String),
    /// `.T.`, `.UNSPECIFIED.`
    Enum(String),
    /// `#12`
    Ref(u64),
    /// `"0123"`
    Binary(String),
    List(Vec<Param>),
    /// `LENGTH_MEASURE(2.5)`
    Typed(String, Vec<Param>),
}

impl Param {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Param::Str(s) => Some(s),
            _ => None,
        }
    }

    /// Strings as JSON strings, lists as arrays, `$` as null; anything else as written.
    pub fn to_json(&self) -> Value {
        match self {
            Param::Null => Value::Null,
            Param::Str(s) => Value::String(s.clone()),
            Param::List(items) => Value::Array(items.iter().map(Param::to_json).collect()),
            other => Value::String(other.to_string()),
        }
    }
}

impl std::fmt::Display for Param {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Param::Null => write!(f, "$"),
            Param::Derived => write!(f, "*"),
            Param::Number(n) => write!(f, "{n}"),
            Param::Str(s) => write!(f, "'{}'", s.replace('\'', "''")),
            Param::Enum(e) => write!(f, ".{e}."),
            Param::Ref(r) => write!(f, "#{r}"),
            Param::Binary(b) => write!(f, "\"{b}\""),
            Param::List(items) => {
                write!(f, "(")?;
                for (i, p) in items.iter().enumerate() {
                    if i > 0 {
                        write!(f, ",")?;
                    }
                    write!(f, "{p}")?;
                }
                write!(f, ")")
            }
            Param::Typed(name, items) => write!(f, "{name}{}", Param::List(items.clone())),
        }
    }
}

/// Where the parse stopped and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub line: usize,
    pub message: String,
}

/// The HEADER section, with the three required entities pulled out.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Header {
    pub description: Vec<String>,
    pub implementation_level: Option<String>,
    pub name: Option<String>,
    pub time_stamp: Option<String>,
    pub author: Vec<String>,
    pub organization: Vec<String>,
    pub preprocessor_version: Option<String>,
    pub originating_system: Option<String>,
    pub authorization: Option<String>,
    pub schema: Vec<String>,
    /// Any other header entity (FILE_POPULATION, SECTION_LANGUAGE, ...), as written.
    pub other: BTreeMap<String, String>,
}

impl Header {
    /// Every field in report order, as JSON, for a field-by-field compare.
    pub fn fields(&self) -> Vec<(String, Value)> {
        let mut v = vec![
            ("description".to_string(), json!(self.description)),
            ("implementation_level".to_string(), json!(self.implementation_level)),
            ("name".to_string(), json!(self.name)),
            ("time_stamp".to_string(), json!(self.time_stamp)),
            ("author".to_string(), json!(self.author)),
            ("organization".to_string(), json!(self.organization)),
            ("preprocessor_version".to_string(), json!(self.preprocessor_version)),
            ("originating_system".to_string(), json!(self.originating_system)),
            ("authorization".to_string(), json!(self.authorization)),
            ("schema".to_string(), json!(self.schema)),
        ];
        for (k, val) in &self.other {
            v.push((k.to_ascii_lowercase(), json!(val)));
        }
        v
    }

    /// The application protocol the schema names, when it is a known one.
    pub fn protocol(&self) -> Option<&'static str> {
        let s = self.schema.first()?.to_ascii_uppercase();
        let id = s.split(|c: char| c.is_whitespace() || c == '{').next().unwrap_or("");
        Some(match id {
            "CONFIG_CONTROL_DESIGN" => "AP203",
            "AP203_CONFIGURATION_CONTROLLED_3D_DESIGN_OF_MECHANICAL_PARTS_AND_ASSEMBLIES_MIM_LF" => "AP203 ed2",
            "AUTOMOTIVE_DESIGN" | "AUTOMOTIVE_DESIGN_CC2" => "AP214",
            "AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF" | "AP242_MANAGED_MODEL_BASED_3D_ENGINEERING" => "AP242",
            "STRUCTURAL_FRAME_SCHEMA" => "CIS/2",
            "IFC2X3" | "IFC4" | "IFC4X3" | "IFC4X3_ADD2" => "IFC",
            _ => return None,
        })
    }
}

/// A named part: a PRODUCT and the version ids of its formations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Part {
    pub id: String,
    pub name: String,
    pub versions: Vec<String>,
}

/// What Statics read from one STEP file.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct StepFile {
    pub header: Header,
    pub protocol: Option<&'static str>,
    pub entity_counts: BTreeMap<String, u64>,
    pub total_entities: u64,
    pub parts: Vec<Part>,
    /// Instance ids defined more than once (a broken file, but readable).
    pub duplicate_ids: u64,
}

const FORMATIONS: [&str; 2] = ["PRODUCT_DEFINITION_FORMATION", "PRODUCT_DEFINITION_FORMATION_WITH_SPECIFIED_SOURCE"];

struct Lexer<'a> {
    s: &'a [u8],
    pos: usize,
    line: usize,
    /// Lists open around the one being read. A hostile file nests them until the stack runs out.
    depth: usize,
}

/// Deeper than any real file nests its lists.
const MOST_DEPTH: usize = 256;

impl<'a> Lexer<'a> {
    fn err<T>(&self, message: impl Into<String>) -> Result<T, ParseError> {
        Err(ParseError { line: self.line, message: message.into() })
    }

    fn peek(&self) -> Option<u8> {
        self.s.get(self.pos).copied()
    }

    fn bump(&mut self) -> Option<u8> {
        let c = self.peek()?;
        self.pos += 1;
        if c == b'\n' {
            self.line += 1;
        }
        Some(c)
    }

    /// Whitespace and `/* comments */`.
    fn skip_ws(&mut self) -> Result<(), ParseError> {
        loop {
            match self.peek() {
                Some(c) if c.is_ascii_whitespace() => {
                    self.bump();
                }
                Some(b'/') if self.s.get(self.pos + 1) == Some(&b'*') => {
                    let start = self.line;
                    self.pos += 2;
                    loop {
                        match self.bump() {
                            None => {
                                return Err(ParseError { line: start, message: "a comment is never closed".into() })
                            }
                            Some(b'*') if self.peek() == Some(b'/') => {
                                self.pos += 1;
                                break;
                            }
                            _ => {}
                        }
                    }
                }
                _ => return Ok(()),
            }
        }
    }

    fn expect(&mut self, c: u8) -> Result<(), ParseError> {
        self.skip_ws()?;
        if self.peek() == Some(c) {
            self.pos += 1;
            Ok(())
        } else {
            let found = self.peek().map(|b| format!("{:?}", b as char)).unwrap_or_else(|| "the end of the file".into());
            self.err(format!("expected {:?}, found {found}", c as char))
        }
    }

    /// A keyword: letters, digits, `_` and `-` (for ISO-10303-21), with an
    /// optional leading `!` for user-defined entities.
    fn keyword(&mut self) -> Result<String, ParseError> {
        self.skip_ws()?;
        let start = self.pos;
        if self.peek() == Some(b'!') {
            self.pos += 1;
        }
        while let Some(c) = self.peek() {
            if c.is_ascii_alphanumeric() || c == b'_' || c == b'-' {
                self.pos += 1;
            } else {
                break;
            }
        }
        if self.pos == start {
            let found = self.peek().map(|b| format!("{:?}", b as char)).unwrap_or_else(|| "the end of the file".into());
            return self.err(format!("expected a keyword, found {found}"));
        }
        Ok(String::from_utf8_lossy(&self.s[start..self.pos]).to_ascii_uppercase())
    }

    /// After the opening quote: up to the closing one, `''` is a quote.
    fn string_body(&mut self) -> Result<String, ParseError> {
        let start_line = self.line;
        let mut raw = Vec::new();
        loop {
            match self.bump() {
                None => return Err(ParseError { line: start_line, message: "a string is never closed".into() }),
                Some(b'\'') if self.peek() == Some(b'\'') => {
                    self.pos += 1;
                    raw.push(b'\'');
                }
                Some(b'\'') => break,
                Some(b'\n') | Some(b'\r') => {} // line breaks inside strings are not part of the value
                Some(c) => raw.push(c),
            }
        }
        Ok(decode_string(&String::from_utf8_lossy(&raw)))
    }

    fn param(&mut self) -> Result<Param, ParseError> {
        self.skip_ws()?;
        match self.peek() {
            Some(b'$') => {
                self.pos += 1;
                Ok(Param::Null)
            }
            Some(b'*') => {
                self.pos += 1;
                Ok(Param::Derived)
            }
            Some(b'\'') => {
                self.pos += 1;
                Ok(Param::Str(self.string_body()?))
            }
            Some(b'"') => {
                self.pos += 1;
                let start = self.pos;
                while let Some(c) = self.peek() {
                    if c == b'"' {
                        break;
                    }
                    self.bump();
                }
                let body = String::from_utf8_lossy(&self.s[start..self.pos]).into_owned();
                self.expect(b'"')?;
                Ok(Param::Binary(body))
            }
            Some(b'.') => {
                self.pos += 1;
                let start = self.pos;
                while let Some(c) = self.peek() {
                    if c == b'.' {
                        break;
                    }
                    if !(c.is_ascii_alphanumeric() || c == b'_') {
                        return self.err("an enumeration is not closed with '.'");
                    }
                    self.pos += 1;
                }
                let body = String::from_utf8_lossy(&self.s[start..self.pos]).to_ascii_uppercase();
                self.expect(b'.')?;
                Ok(Param::Enum(body))
            }
            Some(b'#') => {
                self.pos += 1;
                let start = self.pos;
                while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                    self.pos += 1;
                }
                let digits = std::str::from_utf8(&self.s[start..self.pos]).unwrap_or("");
                match digits.parse() {
                    Ok(n) => Ok(Param::Ref(n)),
                    Err(_) => self.err("'#' is not followed by an instance number"),
                }
            }
            Some(b'(') => Ok(Param::List(self.list()?)),
            Some(c) if c.is_ascii_digit() || c == b'+' || c == b'-' => {
                let start = self.pos;
                while self.peek().is_some_and(|c| c.is_ascii_digit() || b"+-.eE".contains(&c)) {
                    self.pos += 1;
                }
                Ok(Param::Number(String::from_utf8_lossy(&self.s[start..self.pos]).into_owned()))
            }
            Some(c) if c.is_ascii_alphabetic() || c == b'!' => {
                let name = self.keyword()?;
                let items = self.list()?;
                Ok(Param::Typed(name, items))
            }
            Some(c) => self.err(format!("unexpected {:?} in a parameter list", c as char)),
            None => self.err("the file ends inside a parameter list"),
        }
    }

    /// `( p, p, ... )`, possibly empty.
    fn list(&mut self) -> Result<Vec<Param>, ParseError> {
        if self.depth >= MOST_DEPTH {
            return self.err(format!("lists are nested more than {MOST_DEPTH} deep"));
        }
        self.depth += 1;
        let items = self.items();
        self.depth -= 1;
        items
    }

    fn items(&mut self) -> Result<Vec<Param>, ParseError> {
        self.expect(b'(')?;
        let mut items = Vec::new();
        self.skip_ws()?;
        if self.peek() == Some(b')') {
            self.pos += 1;
            return Ok(items);
        }
        loop {
            items.push(self.param()?);
            self.skip_ws()?;
            match self.bump() {
                Some(b',') => continue,
                Some(b')') => return Ok(items),
                Some(c) => return self.err(format!("expected ',' or ')', found {:?}", c as char)),
                None => return self.err("the file ends inside a parameter list"),
            }
        }
    }

    /// Skip to the `;` that ends this statement, stepping over strings,
    /// binaries and comments. Cheap: no values are built.
    fn skip_statement(&mut self) -> Result<(), ParseError> {
        let start = self.line;
        loop {
            self.skip_ws()?;
            match self.bump() {
                None => return Err(ParseError { line: start, message: "an entity is never closed with ';'".into() }),
                Some(b';') => return Ok(()),
                Some(b'\'') => {
                    self.string_body()?;
                }
                Some(b'"') => {
                    while let Some(c) = self.bump() {
                        if c == b'"' {
                            break;
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

/// Decode the ISO 10303-21 control directives in a string: `\\`, `\S\c`
/// (ISO 8859 upper half), `\X\hh` (one ISO 8859-1 byte), `\X2\...\X0\` (UTF-16
/// code units) and `\X4\...\X0\` (UTF-32). `\Pc\` (code page) is dropped.
/// Unknown or broken directives are kept as written.
pub fn decode_string(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = String::new();
    let mut i = 0;
    let hex = |h: &[u8]| std::str::from_utf8(h).ok().and_then(|t| u32::from_str_radix(t, 16).ok());
    while i < b.len() {
        if b[i] != b'\\' {
            let ch = s[i..].chars().next().unwrap_or('\u{fffd}');
            out.push(ch);
            i += ch.len_utf8();
            continue;
        }
        let rest = &b[i..];
        if rest.starts_with(b"\\\\") {
            out.push('\\');
            i += 2;
        } else if rest.len() >= 4 && rest.starts_with(b"\\S\\") && rest[3].is_ascii() {
            out.push(char::from_u32(rest[3] as u32 + 128).unwrap_or('\u{fffd}'));
            i += 4;
        } else if rest.len() >= 4 && rest[1] == b'P' && rest[3] == b'\\' {
            i += 4;
        } else if rest.starts_with(b"\\X2\\") || rest.starts_with(b"\\X4\\") {
            let width = if rest[2] == b'2' { 4 } else { 8 };
            let body_end = rest[4..].windows(4).position(|w| w == b"\\X0\\");
            let decoded = body_end.and_then(|end| {
                let body = &rest[4..4 + end];
                if !body.len().is_multiple_of(width) {
                    return None;
                }
                let units: Option<Vec<u32>> = body.chunks(width).map(hex).collect();
                let units = units?;
                let text = if width == 4 {
                    let u16s: Vec<u16> = units.iter().map(|&u| u as u16).collect();
                    String::from_utf16(&u16s).ok()?
                } else {
                    units.iter().map(|&u| char::from_u32(u)).collect::<Option<String>>()?
                };
                Some((text, 4 + end + 4))
            });
            match decoded {
                Some((text, used)) => {
                    out.push_str(&text);
                    i += used;
                }
                None => {
                    out.push('\\');
                    i += 1;
                }
            }
        } else if rest.len() >= 5 && rest.starts_with(b"\\X\\") {
            match hex(&rest[3..5]).and_then(char::from_u32) {
                Some(c) => {
                    out.push(c);
                    i += 5;
                }
                None => {
                    out.push('\\');
                    i += 1;
                }
            }
        } else {
            out.push('\\');
            i += 1;
        }
    }
    out
}

fn strings(p: Option<&Param>) -> Vec<String> {
    match p {
        Some(Param::List(items)) => items.iter().filter_map(|x| x.as_str().map(String::from)).collect(),
        Some(Param::Str(s)) => vec![s.clone()],
        _ => vec![],
    }
}

fn string(p: Option<&Param>) -> Option<String> {
    p.and_then(Param::as_str).map(String::from)
}

/// Parse a whole STEP file. Only header entities, PRODUCT and its formations
/// are parsed in full; every other instance is counted and skipped.
pub fn parse(text: &str) -> Result<StepFile, ParseError> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut lx = Lexer { s: text.as_bytes(), pos: 0, line: 1, depth: 0 };
    let magic = lx.keyword().map_err(|_| ParseError {
        line: 1,
        message: "not a STEP file: it does not start with ISO-10303-21;".into(),
    })?;
    if magic != "ISO-10303-21" {
        return Err(ParseError { line: 1, message: "not a STEP file: it does not start with ISO-10303-21;".into() });
    }
    lx.expect(b';')?;

    let mut out = StepFile::default();
    let mut seen_header = false;
    let mut seen_ids: BTreeSet<u64> = BTreeSet::new();
    let mut products: BTreeMap<u64, (String, String)> = BTreeMap::new();
    let mut formations: Vec<(String, u64)> = Vec::new();

    loop {
        lx.skip_ws()?;
        if lx.peek().is_none() {
            return lx.err("the file ends without END-ISO-10303-21;");
        }
        let section = lx.keyword()?;
        match section.as_str() {
            "HEADER" => {
                lx.expect(b';')?;
                seen_header = true;
                loop {
                    let name = lx.keyword()?;
                    if name == "ENDSEC" {
                        lx.expect(b';')?;
                        break;
                    }
                    let params = lx.list()?;
                    lx.expect(b';')?;
                    let h = &mut out.header;
                    match name.as_str() {
                        "FILE_DESCRIPTION" => {
                            h.description = strings(params.first());
                            h.implementation_level = string(params.get(1));
                        }
                        "FILE_NAME" => {
                            h.name = string(params.first());
                            h.time_stamp = string(params.get(1));
                            h.author = strings(params.get(2));
                            h.organization = strings(params.get(3));
                            h.preprocessor_version = string(params.get(4));
                            h.originating_system = string(params.get(5));
                            h.authorization = string(params.get(6));
                        }
                        "FILE_SCHEMA" => h.schema = strings(params.first()),
                        _ => {
                            h.other.insert(name.clone(), Param::List(params).to_string());
                        }
                    }
                }
            }
            "DATA" => {
                lx.skip_ws()?;
                if lx.peek() == Some(b'(') {
                    lx.list()?; // edition 3: DATA('name', ('schema'));
                }
                lx.expect(b';')?;
                loop {
                    lx.skip_ws()?;
                    if lx.peek() != Some(b'#') {
                        let k = lx.keyword()?;
                        if k == "ENDSEC" {
                            lx.expect(b';')?;
                            break;
                        }
                        return lx.err(format!("expected an instance (#n = ...) or ENDSEC in DATA, found {k}"));
                    }
                    let Param::Ref(id) = lx.param()? else { return lx.err("expected an instance number") };
                    if !seen_ids.insert(id) {
                        out.duplicate_ids += 1;
                    }
                    lx.expect(b'=')?;
                    lx.skip_ws()?;
                    let type_name = if lx.peek() == Some(b'(') {
                        // A complex instance: (A(...) B(...) C(...)).
                        lx.pos += 1;
                        let mut names = Vec::new();
                        loop {
                            lx.skip_ws()?;
                            if lx.peek() == Some(b')') {
                                lx.pos += 1;
                                break;
                            }
                            names.push(lx.keyword()?);
                            lx.list()?;
                        }
                        lx.expect(b';')?;
                        format!("({})", names.join(" "))
                    } else {
                        let name = lx.keyword()?;
                        if name == "PRODUCT" {
                            let p = lx.list()?;
                            lx.expect(b';')?;
                            products.insert(
                                id,
                                (string(p.first()).unwrap_or_default(), string(p.get(1)).unwrap_or_default()),
                            );
                        } else if FORMATIONS.contains(&name.as_str()) {
                            let p = lx.list()?;
                            lx.expect(b';')?;
                            if let Some(Param::Ref(of)) = p.get(2) {
                                formations.push((string(p.first()).unwrap_or_default(), *of));
                            }
                        } else {
                            lx.skip_statement()?;
                        }
                        name
                    };
                    *out.entity_counts.entry(type_name).or_insert(0) += 1;
                    out.total_entities += 1;
                }
            }
            "ANCHOR" | "REFERENCE" | "SIGNATURE" => {
                // Edition 3 sections: nothing Statics reads. Skip to ENDSEC.
                lx.expect(b';')?;
                loop {
                    lx.skip_ws()?;
                    let at = lx.pos;
                    if lx.keyword().ok().as_deref() == Some("ENDSEC") {
                        lx.expect(b';')?;
                        break;
                    }
                    lx.pos = at;
                    lx.skip_statement()?;
                }
            }
            "END-ISO-10303-21" => {
                lx.expect(b';')?;
                break;
            }
            other => return lx.err(format!("unknown section {other}")),
        }
    }
    if !seen_header {
        return Err(ParseError { line: 1, message: "the file has no HEADER section".into() });
    }

    let mut parts: BTreeMap<String, Part> = BTreeMap::new();
    for (id, (pid, name)) in &products {
        let part = parts.entry(pid.clone()).or_insert_with(|| Part { id: pid.clone(), name: name.clone(), versions: vec![] });
        for (version, of) in &formations {
            if of == id && !part.versions.contains(version) {
                part.versions.push(version.clone());
            }
        }
        part.versions.sort();
    }
    out.parts = parts.into_values().collect();
    out.protocol = out.header.protocol();
    Ok(out)
}

/// One header field that differs.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FieldChange {
    pub field: String,
    pub a: Value,
    pub b: Value,
}

/// One entity type whose count differs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CountChange {
    pub entity: String,
    pub a: u64,
    pub b: u64,
    pub delta: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct EntityDiff {
    pub total_a: u64,
    pub total_b: u64,
    pub types_a: usize,
    pub types_b: usize,
    /// Only the types whose count differs, largest change first.
    pub changed: Vec<CountChange>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PartChange {
    pub id: String,
    pub field: String,
    pub a: Value,
    pub b: Value,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct PartsDiff {
    pub added: Vec<Part>,
    pub removed: Vec<Part>,
    pub changed: Vec<PartChange>,
}

/// The report for two revisions of one STEP file.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct StepReport {
    pub a: String,
    pub b: String,
    pub protocol_a: Option<&'static str>,
    pub protocol_b: Option<&'static str>,
    pub identical_bytes: bool,
    pub header: Vec<FieldChange>,
    pub entities: EntityDiff,
    pub parts: PartsDiff,
    pub warnings: Vec<String>,
    pub not_checked: Vec<String>,
    pub error: Option<ReportError>,
}

/// Always in `not_checked`: no STEP compare here looks at the shape.
pub const GEOMETRY_NOT_CHECKED: &str =
    "geometry, topology and placement: no CAD kernel; entity counts and part names say nothing about shape";

impl StepReport {
    pub fn has_differences(&self) -> bool {
        !self.header.is_empty()
            || !self.entities.changed.is_empty()
            || !self.parts.added.is_empty()
            || !self.parts.removed.is_empty()
            || !self.parts.changed.is_empty()
    }

    /// 2 refused; 0 the bytes are identical; 1 something read differs; 5 the
    /// bytes differ but nothing Statics reads does (the change is in values it
    /// does not compare, such as coordinates).
    pub fn exit_code(&self) -> ExitCode {
        if self.error.is_some() {
            ExitCode::Error
        } else if self.identical_bytes {
            ExitCode::Fine
        } else if self.has_differences() {
            ExitCode::Different
        } else {
            ExitCode::Unchecked
        }
    }

    pub fn verdict(&self) -> String {
        if let Some(e) = &self.error {
            return format!("refused: {}", if e.message.is_empty() { &e.kind } else { &e.message });
        }
        if self.identical_bytes {
            return "same: the files are identical".into();
        }
        if !self.has_differences() {
            return "not checked: the files differ, but not in the header, entity counts or parts; \
                    the change is in values Statics does not compare (such as geometry)"
                .into();
        }
        let p = &self.parts;
        format!(
            "differs: {} header field(s), {} entity type count(s) ({} -> {} instances), parts {} added, {} removed, {} changed",
            self.header.len(),
            self.entities.changed.len(),
            self.entities.total_a,
            self.entities.total_b,
            p.added.len(),
            p.removed.len(),
            p.changed.len()
        )
    }

    pub fn to_text(&self) -> String {
        let mut out = format!("{}\n", self.verdict());
        let show = |v: &Value| match v {
            Value::String(s) => s.clone(),
            Value::Null => "(none)".into(),
            other => other.to_string(),
        };
        for c in &self.header {
            out.push_str(&format!("  header {}: {} -> {}\n", c.field, show(&c.a), show(&c.b)));
        }
        for c in &self.entities.changed {
            out.push_str(&format!("  count {}: {} -> {} ({:+})\n", c.entity, c.a, c.b, c.delta));
        }
        for p in &self.parts.added {
            out.push_str(&format!("  + part {} {} {:?}\n", p.id, p.name, p.versions));
        }
        for p in &self.parts.removed {
            out.push_str(&format!("  - part {} {} {:?}\n", p.id, p.name, p.versions));
        }
        for c in &self.parts.changed {
            out.push_str(&format!("  ~ part {} {}: {} -> {}\n", c.id, c.field, show(&c.a), show(&c.b)));
        }
        for w in &self.warnings {
            out.push_str(&format!("  ! {w}\n"));
        }
        for n in &self.not_checked {
            out.push_str(&format!("  ? not checked: {n}\n"));
        }
        out
    }
}

/// The leading `YYYY-MM-DDTHH:MM:SS` of a time stamp, when it has one. Time
/// zones are not applied; two stamps are only ordered when neither has one or
/// both carry the same suffix.
fn stamp_prefix(s: &str) -> Option<(&str, &str)> {
    let b = s.as_bytes();
    if b.len() < 19 {
        return None;
    }
    let digits = [0, 1, 2, 3, 5, 6, 8, 9, 11, 12, 14, 15, 17, 18];
    if digits.iter().all(|&i| b[i].is_ascii_digit())
        && b[4] == b'-'
        && b[7] == b'-'
        && (b[10] == b'T' || b[10] == b' ')
        && b[13] == b':'
        && b[16] == b':'
    {
        Some((&s[..19], &s[19..]))
    } else {
        None
    }
}

/// Compare STEP file `a` (the older revision) with `b` (the newer).
pub fn compare(a_name: &str, a_text: &str, b_name: &str, b_text: &str) -> StepReport {
    let mut r = StepReport { a: a_name.to_string(), b: b_name.to_string(), ..StepReport::default() };
    let parsed = |side: &str, text: &str| {
        parse(text).map_err(|e| ReportError {
            kind: "read_error".into(),
            message: format!("file {side}: line {}: {}", e.line, e.message),
        })
    };
    let (fa, fb) = match (parsed("a", a_text), parsed("b", b_text)) {
        (Ok(x), Ok(y)) => (x, y),
        (Err(e), _) | (_, Err(e)) => {
            r.error = Some(e);
            return r;
        }
    };
    r.identical_bytes = a_text == b_text;
    r.protocol_a = fa.protocol;
    r.protocol_b = fb.protocol;

    // Header, field by field. Fields only one side has count as changes too.
    let fields_b: BTreeMap<String, Value> = fb.header.fields().into_iter().collect();
    let fields_a: BTreeMap<String, Value> = fa.header.fields().into_iter().collect();
    for (k, va) in fa.header.fields() {
        let vb = fields_b.get(&k).cloned().unwrap_or(Value::Null);
        if va != vb {
            r.header.push(FieldChange { field: k, a: va, b: vb });
        }
    }
    for (k, vb) in fb.header.fields() {
        if !fields_a.contains_key(&k) {
            r.header.push(FieldChange { field: k, a: Value::Null, b: vb });
        }
    }

    // Entity counts.
    let types: BTreeSet<&String> = fa.entity_counts.keys().chain(fb.entity_counts.keys()).collect();
    for t in types {
        let (ca, cb) = (fa.entity_counts.get(t).copied().unwrap_or(0), fb.entity_counts.get(t).copied().unwrap_or(0));
        if ca != cb {
            r.entities.changed.push(CountChange { entity: t.clone(), a: ca, b: cb, delta: cb as i64 - ca as i64 });
        }
    }
    r.entities.changed.sort_by(|x, y| y.delta.abs().cmp(&x.delta.abs()).then_with(|| x.entity.cmp(&y.entity)));
    r.entities.total_a = fa.total_entities;
    r.entities.total_b = fb.total_entities;
    r.entities.types_a = fa.entity_counts.len();
    r.entities.types_b = fb.entity_counts.len();

    // Parts, keyed by PRODUCT id.
    let pa: BTreeMap<&str, &Part> = fa.parts.iter().map(|p| (p.id.as_str(), p)).collect();
    let pb: BTreeMap<&str, &Part> = fb.parts.iter().map(|p| (p.id.as_str(), p)).collect();
    for (id, p) in &pa {
        match pb.get(id) {
            None => r.parts.removed.push((*p).clone()),
            Some(q) => {
                if p.name != q.name {
                    r.parts.changed.push(PartChange { id: id.to_string(), field: "name".into(), a: json!(p.name), b: json!(q.name) });
                }
                if p.versions != q.versions {
                    r.parts.changed.push(PartChange {
                        id: id.to_string(),
                        field: "versions".into(),
                        a: json!(p.versions),
                        b: json!(q.versions),
                    });
                }
            }
        }
    }
    for (id, q) in &pb {
        if !pa.contains_key(id) {
            r.parts.added.push((*q).clone());
        }
    }

    // Warnings.
    if let (Some(ta), Some(tb)) = (&fa.header.time_stamp, &fb.header.time_stamp) {
        if let (Some((da, za)), Some((db, zb))) = (stamp_prefix(ta), stamp_prefix(tb)) {
            if za == zb && db < da {
                r.warnings.push(format!(
                    "the time stamp in b ({tb}) is earlier than in a ({ta}); are a and b the right way round?"
                ));
            }
        }
    }
    if r.protocol_a != r.protocol_b {
        r.warnings.push(format!(
            "the schema changed ({} -> {}): entity counts across application protocols are not like for like",
            r.protocol_a.unwrap_or("unknown"),
            r.protocol_b.unwrap_or("unknown")
        ));
    }
    for (side, f) in [("a", &fa), ("b", &fb)] {
        if f.duplicate_ids > 0 {
            r.warnings.push(format!("{side} defines {} instance id(s) more than once", f.duplicate_ids));
        }
        if f.parts.is_empty() {
            r.not_checked.push(format!("parts in {side}: it has no PRODUCT entity"));
        }
    }
    r.not_checked.push(GEOMETRY_NOT_CHECKED.into());
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_control_directives() {
        assert_eq!(decode_string(r"M\X2\00FC\X0\ller"), "Müller");
        assert_eq!(decode_string(r"\X\E9t\X\E9"), "été");
        assert_eq!(decode_string(r"a\\b"), r"a\b");
        assert_eq!(decode_string(r"\X4\0001F600\X0\"), "\u{1F600}");
        assert_eq!(decode_string(r"\S\i"), "\u{e9}");
        assert_eq!(decode_string(r"\X2\00F"), r"\X2\00F");
        // Only a byte of the lower half can follow \S\. Anything else stays as written, and never ends the reader.
        assert_eq!(decode_string("a\\S\\é"), "a\\S\\é");
    }

    #[test]
    fn params_round_trip() {
        let mut lx = Lexer { s: b"('a''b',$,*,.T.,#12,(1.5E-3,-2),LENGTH_MEASURE(2.))", pos: 0, line: 1, depth: 0 };
        let p = Param::List(lx.list().unwrap());
        assert_eq!(p.to_string(), "('a''b',$,*,.T.,#12,(1.5E-3,-2),LENGTH_MEASURE(2.))");
    }

    /// PRODUCT is read in full, so it is where nested lists cost stack. An entity that is only counted is skipped.
    fn nested(deep: usize) -> String {
        format!("ISO-10303-21;\nHEADER;\nENDSEC;\nDATA;\n#1=PRODUCT{}{};\nENDSEC;\nEND-ISO-10303-21;\n", "(".repeat(deep), ")".repeat(deep))
    }

    #[test]
    fn lists_open_to_the_limit_and_are_refused_behind_it() {
        for deep in [1, 32, 255, 256] {
            assert_eq!(parse(&nested(deep)).unwrap_or_else(|e| panic!("{deep}: {e:?}")).total_entities, 1);
        }
        for deep in [257, 300, 200_000] {
            let e = parse(&nested(deep)).unwrap_err();
            assert_eq!((e.line, e.message.as_str()), (5, "lists are nested more than 256 deep"), "{deep}");
        }
        // Many lists beside each other are not deep, and neither are the lists of a header.
        let beside = nested(1).replace("PRODUCT()", &format!("PRODUCT({}())", "((),()),".repeat(5000)));
        assert_eq!(parse(&beside).unwrap().total_entities, 1);
        let header = nested(1).replace("HEADER;\n", &format!("HEADER;\nFILE_SCHEMA{}{};\n", "(".repeat(300), ")".repeat(300)));
        assert_eq!(parse(&header).unwrap_err().line, 3);
    }

    #[test]
    fn protocol_names() {
        let h = |s: &str| Header { schema: vec![s.into()], ..Header::default() };
        assert_eq!(h("AUTOMOTIVE_DESIGN { 1 0 10303 214 1 1 1 1 }").protocol(), Some("AP214"));
        assert_eq!(h("CONFIG_CONTROL_DESIGN").protocol(), Some("AP203"));
        assert_eq!(h("SOMETHING_ELSE").protocol(), None);
    }

    #[test]
    fn stamps() {
        assert_eq!(stamp_prefix("2026-12-01T10:00:00+01:00"), Some(("2026-12-01T10:00:00", "+01:00")));
        assert_eq!(stamp_prefix("1 Dec 2026"), None);
    }
}
