//! Row 111: release and approval of a design. A record next to the files holds each file's SHA-256 and the steps taken:
//! made, checked, approved (released), or rejected. A step is refused when a file changed or the one who acts is the
//! author, on writing and again on reading. Every line is sealed with the ones before, so a careless edit shows. The seal
//! has no key and a name is typed: without signatures the record proves no identity.
//!
//! Row 27: with `--key` a step is signed (Ed25519) with the key of a person, over everything that stands in the record before it and the step itself. `release status --signers FILE` holds each step
//! against the list of public keys that the company keeps:
//!
//! ```text
//! statics signers 1
//! signer = Ann Poe: may make, key 3b6a27bc...
//! signer = Bo Lund: may check, key 8139770e...
//! end of the signers
//! ```
//! `release new-key` makes the key of a person. Whoever has the key file signs as that person, so it is kept as a password is.

use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use ed25519_dalek::{Signature, Signer as _, SigningKey, VerifyingKey};

use crate::field::{self, Book};
use crate::roundout::{named, need};
use crate::shop;
use crate::verdict;

pub const USAGE: &str = "usage: statics release new FILE.release --revision R (--by NAME | --key NAME.key) FILE...\n       statics release check-off FILE.release (--by NAME | --key NAME.key)\n       statics release approve FILE.release (--by NAME | --key NAME.key)\n       statics release reject FILE.release (--by NAME | --key NAME.key) --why TEXT\n       statics release status FILE.release [--signers FILE.signers]\n       statics release new-key NAME.key --by NAME\n(the FILEs lie in or under the folder of the record)";
const HEADER: &str = "statics release 1";
const KEY: &str = "statics signing key 1";
const SIGNERS: &str = "statics signers 1";
const SIGNERS_END: &str = "end of the signers";
/// What stands before a signature in its line.
const SIGNED: &str = "signed ";

fn today() -> String {
    let days = (SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) / 86_400) as i64;
    civil(days)
}

/// The calendar date of a day since 1 January 1970.
pub fn civil(days: i64) -> String {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    format!("{:04}-{m:02}-{d:02}", yoe + era * 400 + i64::from(m <= 2))
}

fn one_line(what: &str, s: &str) -> Result<String, String> {
    let t = s.trim();
    if t.is_empty() || t.contains(['\n', '\r', '\t']) {
        return Err(format!("{what} has to be one line of text."));
    }
    Ok(t.to_string())
}

pub(crate) fn file_under(dir: &Path, name: &str) -> Result<PathBuf, String> {
    let p = Path::new(name);
    if name.is_empty() || !p.components().all(|c| matches!(c, Component::Normal(_))) {
        return Err(format!("{name}: a file is named by its way down from the folder of the record, with no .. and no /"));
    }
    let mut at = dir.to_path_buf();
    for c in p.components() {
        at.push(c);
        if std::fs::symlink_metadata(&at).is_ok_and(|m| m.file_type().is_symlink()) {
            return Err(format!("{name}: it goes through a link, which is not followed"));
        }
    }
    Ok(at)
}

fn hash(dir: &Path, name: &str) -> Result<String, String> {
    let p = file_under(dir, name)?;
    quarter_report::read_file(&p, crate::LARGEST_FILE).map(|b| quarter_report::sha256(&b)).map_err(|e| format!("{name}: {e}"))
}

struct Record {
    lines: Vec<String>,
    revision: String,
    files: Vec<(String, String)>,
    /// Word, who.
    steps: Vec<(String, String)>,
    /// The public key of each step whose signature fits, in the order of the steps.
    keys: Vec<Option<[u8; 32]>>,
}

/// Everything in the record up to and with this line.
fn so_far(lines: &[String], body: &str) -> String {
    let mut all = lines.join("\n");
    all.push('\n');
    all.push_str(body);
    all
}

fn sealed(lines: &[String], body: &str) -> String {
    format!("{body}\t{}", quarter_report::sha256(so_far(lines, body).as_bytes()))
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex<const N: usize>(s: &str) -> Option<[u8; N]> {
    if s.len() != 2 * N || !s.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let mut out = [0u8; N];
    for (k, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[2 * k..2 * k + 2], 16).ok()?;
    }
    Some(out)
}

/// What is signed: these words first, so that the signature says nothing anywhere else.
fn message(lines: &[String], body: &str) -> Vec<u8> {
    format!("statics release signature 1\n{}", so_far(lines, body)).into_bytes()
}

/// The step with its signature behind it, when there is a key.
fn signed(lines: &[String], body: String, key: Option<&SigningKey>) -> String {
    let Some(key) = key else { return body };
    let signature: Signature = key.sign(&message(lines, &body));
    format!("{body}\t{SIGNED}{} {}", hex(&key.verifying_key().to_bytes()), hex(&signature.to_bytes()))
}

/// The name and the key of a key file.
fn read_key(path: &str) -> Result<(String, SigningKey), String> {
    let text = quarter_report::read_text(Path::new(path), crate::LARGEST_FILE).map_err(|e| format!("{path}: {e}"))?;
    let l: Vec<&str> = text.lines().collect();
    let [KEY, name, key] = l[..] else { return Err(format!("{path}: this is no key file of statics release new-key.")) };
    let seed: [u8; 32] = unhex(key).ok_or_else(|| format!("{path}: the key is damaged."))?;
    Ok((one_line("the name in the key file", name)?, SigningKey::from_bytes(&seed)))
}

struct SignerOf {
    name: String,
    key: [u8; 32],
    /// The steps that this person may take, as the words of the record.
    may: Vec<&'static str>,
}

fn plain(name: &str) -> String {
    name.split_whitespace().collect::<String>().to_lowercase()
}

fn read_signers(path: &str) -> Result<Vec<SignerOf>, String> {
    let text = quarter_report::read_text(Path::new(path), crate::LARGEST_FILE).map_err(|e| format!("{path}: {e}"))?;
    let read = || -> Result<Vec<SignerOf>, String> {
        let mut b = Book::new(field::items(&text, SIGNERS, SIGNERS_END, "signers")?);
        let mut out: Vec<SignerOf> = vec![];
        for g in b.many("signer") {
            let (name, m) = named(&g, &["may", "key"])?;
            let key: [u8; 32] = unhex(&need(&m, "key", &g)?.1).ok_or_else(|| format!("line {}: a public key is 64 digits, 0 to 9 and a to f.", g.0))?;
            let mut may: Vec<&'static str> = vec![];
            for w in need(&m, "may", &g)?.1.split('+') {
                may.push(match w.trim() {
                    "make" => "made",
                    "check" => "checked",
                    "approve" => "approved",
                    o => return Err(format!("line {}: \"{o}\" has to be make, check or approve, with + between them.", g.0)),
                });
            }
            // One key for two names, or two for one, and a signature would not say who.
            if let Some(o) = out.iter().find(|o| o.key == key || plain(&o.name) == plain(&name)) {
                return Err(format!("line {}: the name or the key of {name} is there already, for {}.", g.0, o.name));
            }
            out.push(SignerOf { name, key, may });
        }
        b.finish("signer")?;
        if out.is_empty() {
            return Err("there is no signer.".into());
        }
        Ok(out)
    };
    read().map_err(|e| format!("{path}: {e}"))
}

fn read(path: &Path) -> Result<Record, String> {
    let text = quarter_report::read_text(path, crate::LARGEST_FILE).map_err(|e| format!("{}: {e}", path.display()))?;
    let lines: Vec<String> = text.lines().map(str::to_string).collect();
    if lines.first().map(String::as_str) != Some(HEADER) || !text.ends_with('\n') {
        return Err("this is not a release record, or it is cut.".into());
    }
    let mut r = Record { lines: vec![HEADER.into()], revision: String::new(), files: vec![], steps: vec![], keys: vec![] };
    for (n, line) in lines.iter().enumerate().skip(1) {
        let Some((body, _)) = line.rsplit_once('\t') else { return Err(format!("line {}: the record was changed by hand.", n + 1)) };
        if sealed(&r.lines, body) != *line {
            return Err(format!("line {}: the seal does not fit, so the record was changed by hand or damaged.", n + 1));
        }
        // A signature is held here whether or not a list of signers was given: one that does not fit is never passed over.
        let step = ["made\t", "checked\t", "approved\t", "rejected\t"].iter().any(|w| body.starts_with(w));
        let (said, key) = match body.rsplit_once('\t').filter(|_| step).and_then(|(b, s)| s.strip_prefix(SIGNED).map(|s| (b, s))) {
            None => (body, None),
            Some((b, s)) => {
                let fits = || -> Option<[u8; 32]> {
                    let (key, signature) = s.split_once(' ')?;
                    let key: [u8; 32] = unhex(key)?;
                    let signature: [u8; 64] = unhex(signature)?;
                    VerifyingKey::from_bytes(&key).ok()?.verify_strict(&message(&r.lines, b), &Signature::from_bytes(&signature)).ok()?;
                    Some(key)
                };
                (b, Some(fits().ok_or_else(|| format!("line {}: the signature does not fit, so the record was changed after it was signed, or damaged.", n + 1))?))
            }
        };
        let f: Vec<&str> = said.split('\t').collect();
        match f[..] {
            ["revision", v] if r.steps.is_empty() => r.revision = v.into(),
            ["file", sum, name] if r.steps.is_empty() => r.files.push((name.into(), sum.into())),
            [word @ ("made" | "checked" | "approved" | "rejected"), who, ..] => {
                // The seal has no key, so a line can be written by anyone: the order and the actors are held here too.
                if let Some(why) = r.not_allowed(word, who) {
                    return Err(format!("line {}: \"{word} by {who}\" cannot stand here: {why}.", n + 1));
                }
                r.steps.push((word.into(), who.into()));
                r.keys.push(key);
            }
            _ => return Err(format!("line {}: not understood, or out of its place.", n + 1)),
        }
        r.lines.push(line.clone());
    }
    if r.files.is_empty() || r.steps.first().map(|s| s.0.as_str()) != Some("made") {
        return Err("the record lists no file, so it may be cut.".into());
    }
    Ok(r)
}

impl Record {
    fn state(&self) -> &'static str {
        match self.steps.last().map(|s| s.0.as_str()) {
            Some("checked") => "checked",
            Some("approved") => "released",
            Some("rejected") => "rejected",
            _ => "draft",
        }
    }
    /// Why this step may not follow the ones so far.
    fn not_allowed(&self, word: &str, who: &str) -> Option<String> {
        let is = |a: &str| plain(a) == plain(who);
        if plain(who).is_empty() {
            return Some("no one is named".into());
        }
        if self.steps.is_empty() {
            return (word != "made").then(|| "the record has not been made".into());
        }
        let state = self.state();
        match word {
            "made" => Some("it was made already".into()),
            "rejected" => (state == "released" || state == "rejected").then(|| format!("it is {state} already")),
            _ => {
                let after = if word == "checked" { "draft" } else { "checked" };
                if state != after {
                    Some(format!("it is {state}, and this step needs it {after}"))
                } else if self.steps.first().is_some_and(|s| is(&s.1)) {
                    Some("that is the author, and it has to be someone else".into())
                } else if word == "approved" && self.steps.iter().any(|s| s.0 == "checked" && is(&s.1)) {
                    Some("the one who checked it off cannot also approve it".into())
                } else {
                    None
                }
            }
        }
    }
    /// What is wrong with the signatures of the steps, held against the list of those who may sign.
    fn unsigned(&self, signers: &[SignerOf]) -> Vec<String> {
        self.steps.iter().zip(&self.keys).filter_map(|((word, who), key)| {
            let Some(key) = key else { return Some(format!("{word} by {who} is not signed")) };
            let Some(s) = signers.iter().find(|s| s.key == *key) else { return Some(format!("{word} by {who} is signed with a key that is not on the list")) };
            if plain(&s.name) != plain(who) {
                return Some(format!("{word} by {who} is signed with the key of {}", s.name));
            }
            // Whoever may take any step may also stop the release.
            (word != "rejected" && !s.may.contains(&word.as_str())).then(|| format!("{who} may not do this step: {word}"))
        }).collect()
    }
    fn changed(&self, dir: &Path) -> Vec<String> {
        self.files.iter().filter_map(|(name, sum)| match hash(dir, name) {
            Ok(h) if h == *sum => None,
            Ok(_) => Some(format!("{name} was changed")),
            Err(e) => Some(format!("{name} is missing or cannot be read ({e})")),
        }).collect()
    }
}

/// A new file that only its owner may read, where the system knows such a thing.
fn write_private(path: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    let mut open = std::fs::OpenOptions::new();
    open.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut open, 0o600);
    open.open(path).and_then(|mut f| f.write_all(bytes)).map_err(|e| format!("{} was not written: {e}", path.display()))
}

fn run(argv: &[String]) -> Result<(String, i32), String> {
    let mut words = vec![];
    let mut opts: Vec<(&str, &String)> = vec![];
    let mut it = argv.iter();
    while let Some(a) = it.next() {
        if ["--by", "--revision", "--why", "--key", "--signers"].contains(&a.as_str()) {
            if opts.iter().any(|o| o.0 == a) {
                return Err(format!("{a} is there twice."));
            }
            opts.push((a, it.next().ok_or_else(|| format!("{a} needs a value."))?));
        } else if a.starts_with("--") {
            return Err(format!("{a} is not known.\n{USAGE}"));
        } else {
            words.push(a);
        }
    }
    let opt = |k: &str| opts.iter().find(|o| o.0 == k).map(|o| o.1.as_str()).ok_or_else(|| format!("{k} is needed.\n{USAGE}"));
    let has = |k: &str| opts.iter().find(|o| o.0 == k).map(|o| o.1.as_str());
    let (Some(verb), Some(file)) = (words.first(), words.get(1)) else { return Err(USAGE.into()) };
    let path = Path::new(file.as_str());
    let dir = path.parent().filter(|p| !p.as_os_str().is_empty()).map_or_else(|| PathBuf::from("."), Path::to_path_buf);
    if has("--signers").is_some() && verb.as_str() != "status" {
        return Err(format!("--signers belongs to status.\n{USAGE}"));
    }
    if has("--key").is_some() && ["status", "new-key"].contains(&verb.as_str()) {
        return Err(format!("--key belongs to a step that is signed.\n{USAGE}"));
    }
    if verb.as_str() == "new-key" {
        if words.len() != 2 {
            return Err(USAGE.into());
        }
        let by = one_line("--by", opt("--by")?)?;
        if by.contains([':', ',']) {
            return Err("a name with a colon or a comma has no place in the list of signers.".into());
        }
        let mut seed = [0u8; 32];
        getrandom::getrandom(&mut seed).map_err(|e| format!("no key was made: {e}"))?;
        write_private(path, format!("{KEY}\n{by}\n{}\n", hex(&seed)).as_bytes())?;
        let public = hex(&SigningKey::from_bytes(&seed).verifying_key().to_bytes());
        return Ok((format!("{file} is the key of {by}. Keep it as you keep a password, and give it to nobody.\nThe line for the list of signers, with the steps that {by} may take:\nsigner = {by}: may make + check + approve, key {public}\n"), 0));
    }
    let key = has("--key").map(read_key).transpose()?;
    // The name of a signed step is the one of its key.
    let actor = || -> Result<String, String> {
        match (&key, has("--by")) {
            (Some((name, _)), Some(by)) if plain(name) != plain(by) => Err(format!("the key is the one of {name}, not of {by}.")),
            (Some((name, _)), _) => Ok(name.clone()),
            _ => one_line("--by", opt("--by")?),
        }
    };
    let pen = key.as_ref().map(|k| &k.1);
    if verb.as_str() == "new" {
        let by = actor()?;
        let revision = one_line("--revision", opt("--revision")?)?;
        let files = &words[2..];
        if files.is_empty() {
            return Err(format!("name the files that are released.\n{USAGE}"));
        }
        let mut lines = vec![HEADER.to_string()];
        lines.push(sealed(&lines, &format!("revision\t{revision}")));
        for f in files {
            let name = one_line("a file name", f)?;
            if files.iter().filter(|x| x.as_str() == f.as_str()).count() > 1 {
                return Err(format!("{name} is named twice."));
            }
            let sum = hash(&dir, &name)?;
            lines.push(sealed(&lines, &format!("file\t{sum}\t{name}")));
        }
        let made = signed(&lines, format!("made\t{by}\t{}", today()), pen);
        lines.push(sealed(&lines, &made));
        shop::write_new(path, (lines.join("\n") + "\n").as_bytes())?;
        return Ok((format!("draft record of revision {revision} with {} file(s); next: check-off by someone else\n", files.len()), 0));
    }
    if words.len() != 2 {
        return Err(USAGE.into());
    }
    let r = read(path)?;
    let changed = r.changed(&dir);
    if verb.as_str() == "status" {
        let mut out = format!("revision {}: {}\n", r.revision, r.state());
        for line in &r.lines[1..] {
            let f: Vec<&str> = line.split('\t').collect();
            if ["made", "checked", "approved", "rejected"].contains(&f[0]) {
                let pen = f.iter().any(|x| x.starts_with(SIGNED));
                // Word, name, day, the reason of a rejection, the signature, the seal.
                let why = if f[0] == "rejected" { format!(": {}", f.get(3).copied().unwrap_or_default()) } else { String::new() };
                out += &format!("{} by {} on {}{why}{}\n", f[0], f[1], f[2], if pen { " (signed)" } else { "" });
            }
        }
        r.files.iter().for_each(|(n, s)| out += &format!("file {n} {s}\n"));
        changed.iter().for_each(|c| out += &format!("[FAIL] {c}\n"));
        let mut open: Vec<String> = vec![];
        if let Some(list) = has("--signers") {
            open = r.unsigned(&read_signers(list)?);
            open.iter().for_each(|c| out += &format!("[FAIL] {c}\n"));
        }
        let code = if !changed.is_empty() || !open.is_empty() || r.state() == "rejected" { 3 } else if r.state() == "released" { 0 } else { 5 };
        if code == 0 {
            out += "[PASS] every file is as it was released\n";
        }
        if has("--signers").is_some() {
            if open.is_empty() {
                out += "[PASS] every step is signed by one who may take it\n";
            }
            out += "A signature says that the key of that person was used. Whether it was the person, and whether the list of signers is the right one, is not seen here. Lines taken off the end of the record do not show: keep the record under version control.\n";
            return Ok((out, code));
        }
        out += "This proves no identity: names are typed and the seal has no key, so anyone who can write the file can add steps under any name. Sign the steps with --key and hold them against --signers. Lines taken off the end of the record do not show: keep the record under version control.\n";
        return Ok((out, code));
    }
    let by = actor()?;
    let word = match verb.as_str() {
        "check-off" => "checked",
        "approve" => "approved",
        "reject" => "rejected",
        _ => return Err(USAGE.into()),
    };
    if let Some(why) = r.not_allowed(word, &by) {
        return Err(format!("{verb} by {by} is not possible: {why}."));
    }
    if word != "rejected" && !changed.is_empty() {
        return Err(format!("{}. Make a new record for the changed files.", changed.join("; ")));
    }
    let why = if word == "rejected" { format!("\t{}", one_line("--why", opt("--why")?)?) } else { String::new() };
    if why.trim_start().starts_with(SIGNED) {
        return Err("a reason that begins with \"signed\" could be taken for a signature. Say it in other words.".into());
    }
    let line = sealed(&r.lines, &signed(&r.lines, format!("{word}\t{by}\t{}{why}", today()), pen));
    // Added at the end, so what stood there is not written again.
    use std::io::Write;
    std::fs::OpenOptions::new().append(true).open(path).and_then(|mut f| f.write_all(format!("{line}\n").as_bytes())).map_err(|e| format!("{file}: {e}"))?;
    Ok((format!("{word} by {by}\n"), 0))
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    match run(argv) {
        Ok((o, c)) => (o, String::new(), c),
        Err(e) => verdict::bad(e),
    }
}
