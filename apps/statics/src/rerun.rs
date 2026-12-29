//! Row 238: a calculation worked again after its loads or its drawing changed: `statics rerun COMMAND OLD NEW [--json]`.
//!
//! COMMAND is any command of Statics that takes one file and answers with checks. Both files are worked now, by this version. The answer
//! lists the lines that changed and every margin before and after, and its result is the one of the new file.

use serde_json::Value;

use crate::job::{read_text, Job};
use crate::margins::Say;
use crate::verdict::{bad, Check};

const USAGE: &str = "usage: statics rerun COMMAND OLD NEW [--json]\n";
pub type Run<'a> = &'a dyn Fn(&str, &[String]) -> Option<(String, String, i32)>;

/// The lines that hold something, without notes, each with its spaces made one.
fn lines(text: &str) -> Vec<String> {
    text.lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|l| !l.is_empty() && !l.starts_with('#')).collect()
}

/// What is in `a` and not in `b`, each line as often as it stands there.
fn only(a: &[String], b: &[String]) -> Vec<String> {
    let mut left = b.to_vec();
    a.iter().filter(|l| match left.iter().position(|x| x == *l) {
        Some(i) => { left.remove(i); false }
        None => true,
    }).cloned().collect()
}

pub(crate) struct One {
    pub name: String,
    pub say: Say,
    pub margin: Option<f64>,
    pub unit: String,
    pub detail: String,
}

pub(crate) fn checks(v: &Value) -> Option<Vec<One>> {
    let mut out: Vec<One> = vec![];
    for c in v["checks"].as_array()? {
        let word = c["result"].as_str()?;
        let say = match word { "PASS" => Say::Pass, "FAIL" => Say::Fail, "Not checked" => Say::NotChecked, _ => return None };
        let text = |k: &str| c[k].as_str().unwrap_or_default().to_string();
        let name = c["check"].as_str()?.to_string();
        // Two checks of one name are told apart by their order.
        let n = out.iter().filter(|o| o.name == name || o.name.starts_with(&format!("{name} ("))).count();
        out.push(One { name: if n > 0 { format!("{name} ({})", n + 1) } else { name }, say, margin: c["margin"].as_f64(), unit: text("margin_unit"), detail: text("detail") });
    }
    Some(out)
}

fn told(o: &One) -> String {
    let m = o.margin.map_or(String::new(), |m| format!(", margin {} {}", quarter_units::number(m), o.unit));
    format!("{}{}", crate::verdict::word(o.say), m.trim_end())
}

fn work(cmd: &str, old: &str, new: &str, run: Run) -> Result<Job, String> {
    let (a, b) = (lines(&read_text(old)?), lines(&read_text(new)?));
    let answer = |file: &str| -> Result<(Value, i32), String> {
        let (out, err, code) = run(cmd, &[file.to_string(), "--json".into()]).ok_or_else(|| format!("\"{cmd}\" is not a command that can be run again here."))?;
        if ![0, 3, 5].contains(&code) {
            return Err(format!("{file} was refused by {cmd}: {}", err.trim()));
        }
        Ok((serde_json::from_str(&out).map_err(|_| format!("{cmd} gives no answer that can be compared."))?, code))
    };
    let ((va, _), (vb, code)) = (answer(old)?, answer(new)?);
    let none = || format!("{cmd} gives no checks that can be compared.");
    let (before, after) = (checks(&va).ok_or_else(none)?, checks(&vb).ok_or_else(none)?);
    let mut j = Job::new(format!("{cmd}, worked again: {old} and {new}"));
    let (gone, came) = (only(&a, &b), only(&b, &a));
    if gone.is_empty() && came.is_empty() {
        j.lines.push(if a == b { "Nothing changed in the input.".into() } else { "The lines of the input are the same, in another order.".into() });
    }
    gone.iter().for_each(|l| j.lines.push(format!("[before] {l}")));
    came.iter().for_each(|l| j.lines.push(format!("[now] {l}")));
    for n in &after {
        let was = before.iter().find(|o| o.name == n.name);
        let detail = format!("before: {}; now: {}. {}", was.map_or("not there".into(), told), told(n), n.detail);
        if let (Some(x), Some(y)) = (was.and_then(|o| o.margin), n.margin) {
            j.value(format!("{}, change of the margin", n.name), y - x, &n.unit);
        }
        j.checks.push(Check { name: n.name.clone(), say: n.say, margin: n.margin, unit: n.unit.clone(), detail });
    }
    for o in before.iter().filter(|o| !after.iter().any(|n| n.name == o.name)) {
        j.checks.push(Check::not_checked(o.name.clone(), format!("before: {}. The new file does not check it any more.", told(o))));
    }
    // The command itself may hold back a pass for a reason that is in no check.
    if code != 0 && j.code() == 0 {
        j.checks.push(Check::not_checked("the new file as a whole", format!("{cmd} does not pass it. Run {cmd} on it to read why.")));
    }
    Ok(j)
}

pub fn cli(args: &[String], run: Run) -> (String, String, i32) {
    let js = args.iter().any(|a| a == "--json");
    let words: Vec<&String> = args.iter().filter(|a| *a != "--json").collect();
    let [cmd, old, new] = words[..] else { return bad(USAGE.into()) };
    if [cmd, old, new].iter().any(|w| w.starts_with("--")) {
        return bad(USAGE.into());
    }
    match work(cmd, old, new, run) { Ok(j) => j.out(js), Err(e) => bad(e) }
}
