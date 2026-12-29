//! What the commands `shear`, `factors`, `allowable`, `wing`, `blade`, `lcf`, `thermstress` and `joint` share: the answer as text or JSON,
//! a line `name: key value, key value`, a small linear solve, and the reading of a safety factor.

use std::collections::BTreeMap;

use quarter_units::{number, Kind};
use serde_json::{json, Value};

use crate::field::{plain, qty, Got};
use crate::verdict::{self, bad, parse_args, pretty, read_file, Check};

/// An answer: the lines of numbers, the checks, what was assumed, and the numbers for `--json`.
#[derive(Default)]
pub struct Out {
    pub title: String,
    pub lines: Vec<String>,
    pub checks: Vec<Check>,
    pub notes: Vec<String>,
    pub data: serde_json::Map<String, Value>,
}

impl Out {
    pub fn code(&self) -> i32 {
        verdict::code(&self.checks)
    }

    pub fn put(&mut self, key: &str, v: Value) {
        self.data.insert(key.to_string(), v);
    }

    pub fn text(&self) -> String {
        let mut t = format!("{}\n", self.title);
        for l in &self.lines {
            t += l;
            t.push('\n');
        }
        t += &verdict::checks_text(&self.checks);
        for n in &self.notes {
            t += &format!("Note: {n}\n");
        }
        if !self.checks.is_empty() {
            t += &format!("Result: {}\n", verdict::result_word(self.code()));
        }
        t
    }

    pub fn json(&self) -> Value {
        let mut m = self.data.clone();
        m.insert("title".into(), json!(self.title));
        m.insert("checks".into(), json!(verdict::checks_json(&self.checks)));
        m.insert("notes".into(), json!(self.notes));
        m.insert("result".into(), json!(if self.checks.is_empty() { "worked out, nothing held against a limit" } else { verdict::result_word(self.code()) }));
        Value::Object(m)
    }
}

/// The command line `statics NAME FILE [--json]`.
pub fn one_file(args: &[String], usage: &str, run: impl Fn(&str) -> Result<Out, String>) -> (String, String, i32) {
    let a = match parse_args(args, usage, &[]) { Ok(a) => a, Err(e) => return bad(e) };
    answer(read_file(&a.file).and_then(|t| run(&t)), a.json)
}

pub fn answer(r: Result<Out, String>, as_json: bool) -> (String, String, i32) {
    match r {
        Ok(o) => if as_json { pretty(&o.json(), o.code()) } else { (o.text(), String::new(), o.code()) },
        Err(e) => bad(e),
    }
}

/// "NAME: key value, key value": the name and the values by key. Each key is one of `keys` and stands once.
pub fn named(g: &Got, keys: &[&str]) -> Result<(String, BTreeMap<String, Got>), String> {
    let (line, v) = (g.0, &g.1);
    let Some((name, rest)) = v.split_once(':') else { return Err(format!("line {line}: \"{v}\" has to be a name, then a colon, then {}.", keys.join(", "))) };
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err(format!("line {line}: the name before the colon is missing."));
    }
    let mut out = BTreeMap::new();
    for part in rest.split(',') {
        let p = part.split_whitespace().collect::<Vec<_>>().join(" ");
        // The longest key first, so that "compression" is not read as a shorter key that begins it.
        let key = keys.iter().filter(|k| p.to_lowercase().starts_with(&format!("{k} "))).max_by_key(|k| k.len());
        let Some(key) = key else { return Err(format!("line {line}: \"{p}\" is not understood. It begins with one of: {}.", keys.join(", "))) };
        if out.insert(key.to_string(), (line, p[key.len() + 1..].trim().to_string())).is_some() {
            return Err(format!("line {line}: \"{key}\" is there twice."));
        }
    }
    Ok((name, out))
}

pub fn need<'a>(m: &'a BTreeMap<String, Got>, key: &str, g: &Got) -> Result<&'a Got, String> {
    m.get(key).ok_or_else(|| format!("line {}: \"{key}\" is missing.", g.0))
}

pub fn get(m: &BTreeMap<String, Got>, key: &str, g: &Got, kind: Kind) -> Result<f64, String> {
    qty(key, need(m, key, g)?, kind)
}

pub fn get_pos(m: &BTreeMap<String, Got>, key: &str, g: &Got, kind: Kind) -> Result<f64, String> {
    let v = get(m, key, g, kind)?;
    if v <= 0. {
        return Err(format!("line {}: the {key} has to be more than 0.", g.0));
    }
    Ok(v)
}

/// A factor: a plain number of 1 or more.
pub fn factor(name: &str, g: &Got) -> Result<f64, String> {
    let v = plain(name, g)?;
    if v < 1. {
        return Err(format!("line {}: the {name} is {}. A factor is 1 or more.", g.0, number(v)));
    }
    Ok(v)
}

/// Gauss elimination with partial pivoting. None when the equations do not fix the answer.
pub fn solve(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    if a.len() != n {
        return None;
    }
    // Each equation on its own scale, so that equations in other units can be compared.
    for (row, rhs) in a.iter_mut().zip(b.iter_mut()) {
        let s = row.iter().fold(0., |m: f64, v| m.max(v.abs()));
        if s == 0. || !s.is_finite() {
            return None;
        }
        row.iter_mut().for_each(|v| *v /= s);
        *rhs /= s;
    }
    for k in 0..n {
        let p = (k..n).max_by(|&i, &j| a[i][k].abs().total_cmp(&a[j][k].abs()))?;
        if a[p][k].abs() < 1e-10 {
            return None;
        }
        a.swap(k, p);
        b.swap(k, p);
        let pivot = a[k].clone();
        for i in k + 1..n {
            let f = a[i][k] / pivot[k];
            for (v, p) in a[i].iter_mut().zip(&pivot).skip(k) {
                *v -= f * p;
            }
            b[i] -= f * b[k];
        }
    }
    let mut x = vec![0.; n];
    for k in (0..n).rev() {
        let s: f64 = (k + 1..n).map(|j| a[k][j] * x[j]).sum();
        x[k] = (b[k] - s) / a[k][k];
    }
    x.iter().all(|v| v.is_finite()).then_some(x)
}
