//! Two runs of a calculation sheet beside each other: what was changed between them, and what that did to the verdicts.
//! For a part from another maker, another material, or another chain of sizes.

use std::collections::BTreeMap;

use quarter_report::{Answer, Verdict};

use crate::sheet::{bounds, fields, points, Check, Now, Sheet, MADE};

/// One limit in both runs.
#[derive(Clone, Debug, PartialEq)]
pub struct Pair {
    pub place: String,
    pub what: String,
    /// "PASS, 7.83 (limit ≥ 2)", or nothing when this run does not have it.
    pub before: Option<String>,
    pub after: Option<String>,
    /// Another word, or in only one of the two runs. Another value alone is not that.
    pub turned: bool,
    /// The limit itself asks for less than before.
    pub looser: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Again {
    /// What a person changed, in sentences.
    pub changed: Vec<String>,
    /// Those that turned first.
    pub pairs: Vec<Pair>,
    pub exit_code: i32,
}

fn or_none(s: &str) -> String {
    if s.trim().is_empty() { "nothing".into() } else { format!("\"{}\"", s.trim()) }
}

impl Again {
    pub fn headline(&self) -> String {
        let count = |n: usize, one: &str, more: &str| format!("{n} {}", if n == 1 { one } else { more });
        let turned = self.pairs.iter().filter(|p| p.turned).count();
        if self.changed.is_empty() && turned == 0 { return "Nothing was changed between the two runs. Every verdict is the same.".into() }
        format!("{} between the two runs. {} with it.", count(self.changed.len(), "change", "changes"), count(turned, "verdict changed", "verdicts changed"))
    }

    /// Each limit in words: which one, and what it was in both runs.
    pub fn lines(&self) -> Vec<String> {
        self.pairs.iter().map(|p| {
            let mark = if p.before.is_none() { "new" } else if p.after.is_none() { "gone" } else if p.turned { "verdict changed" } else { "same verdict" };
            let run = |r: &Option<String>| r.clone().unwrap_or_else(|| "not in this run".into());
            let both = if p.before == p.after { format!("{}, in both runs", run(&p.after)) } else { format!("before: {} | now: {}", run(&p.before), run(&p.after)) };
            format!("[{mark}] {}, {}: {both}{}", p.place, p.what, if p.looser { " | The limit asks for less than before." } else { "" })
        }).collect()
    }

    pub fn json(&self) -> serde_json::Value {
        serde_json::json!({
            "changed": self.changed,
            "verdicts": self.pairs.iter().map(|p| serde_json::json!({"check": p.place, "what": p.what, "before": p.before, "now": p.after, "changed": p.turned, "limit_asks_less": p.looser})).collect::<Vec<_>>(),
            "exit_code": self.exit_code,
        })
    }
}

/// Which of the new ones belongs to each old one: by the first rule that finds one, each only once.
fn match_up<T>(old: &[T], new: &[T], rules: &[&dyn Fn(usize, usize) -> bool]) -> Vec<Option<usize>> {
    let (mut to, mut taken) = (vec![None; old.len()], vec![false; new.len()]);
    for same in rules {
        for (a, slot) in to.iter_mut().enumerate().filter(|t| t.1.is_none()) {
            if let Some(b) = (0..new.len()).find(|b| !taken[*b] && same(a, *b)) {
                (*slot, taken[b]) = (Some(b), true);
            }
        }
    }
    to
}

fn check_changes(old: (&Sheet, usize), new: (&Sheet, usize), label: &str, out: &mut Vec<String>) {
    let (a, b) = (&old.0.checks[old.1], &new.0.checks[new.1]);
    let mut say = |what: &str, x: &str, y: &str| {
        if x.trim() != y.trim() {
            out.push(format!("{label}, {what}: from {} to {}", or_none(x), or_none(y)));
        }
    };
    say("name", &a.name, &b.name);
    say("source of loads and dimensions", &a.why, &b.why);
    if a.is_stack() {
        say("name of the gap", &a.value("gap"), &b.value("gap"));
        say("lowest temperature", &a.value("cold"), &b.value("cold"));
        say("highest temperature", &a.value("hot"), &b.value("hot"));
    } else {
        // A box that only one of the two runs asks for is a change too.
        let shown = |(s, n): (&Sheet, usize)| { let (c, units) = (&s.checks[n], s.stated()); let given = |id: &str| c.value(id); fields(c.sum(), &given).map(|f| (f.id, s.told(&units, n, f))).collect::<BTreeMap<_, _>>() };
        let (x, y) = (shown(old), shown(new));
        for f in a.sum().fields {
            say(f.name, x.get(f.id).map_or("", |v| v), y.get(f.id).map_or("", |v| v));
        }
    }
    let limit = |c: &Check, id: &str| c.limits.get(id).cloned().unwrap_or_default();
    if a.is_stack() {
        say("limit: smallest gap allowed", &limit(a, "least"), &limit(b, "least"));
        say("limit: largest gap allowed", &limit(a, "most"), &limit(b, "most"));
    }
    bounds(a.kind).iter().for_each(|l| say(&format!("limit: {}", l.name), &limit(a, l.id), &limit(b, l.id)));
    for p in points(a.kind) {
        let word = |all: &BTreeMap<&'static str, String>| all.get(p.0).cloned().unwrap_or_default();
        say(&format!("statement on \"{}\", checked in", p.1), &word(&a.seen), &word(&b.seen));
        say(&format!("statement on \"{}\", does not apply because", p.1), &word(&a.waived), &word(&b.waived));
    }

    // ---------- the chain of a tolerance stack
    let rows = |c: &Check| c.chain.iter().filter(|r| !r.blank()).cloned().collect::<Vec<_>>();
    let (x, y) = (rows(a), rows(b));
    let name = |r: &crate::stack::Row| r.name.trim().to_lowercase();
    // Another name at the same place is the part of another maker. A chain of another length is another architecture, and there
    // the place says nothing.
    let to = match_up(&x, &y, &[&|i, j| name(&x[i]) == name(&y[j]), &|i, j| x.len() == y.len() && i == j]);
    for (r, j) in x.iter().zip(&to) {
        let Some(n) = j.map(|j| &y[j]) else {
            out.push(format!("{label}: the size {} is no longer in the chain", or_none(&r.name)));
            continue;
        };
        if r.name.trim() != n.name.trim() {
            out.push(format!("{label}: the size {} is now {}", or_none(&r.name), or_none(&n.name)));
        }
        for (what, p, q) in [("nominal", &r.nominal, &n.nominal), ("plus", &r.plus, &n.plus), ("minus", &r.minus, &n.minus), ("direction", &r.dir, &n.dir), ("material or expansion", &r.grows, &n.grows), ("its own temperatures", &r.at, &n.at)] {
            if p.trim() != q.trim() {
                out.push(format!("{label}, size {}, {what}: from {} to {}", or_none(&n.name), or_none(p), or_none(q)));
            }
        }
    }
    for (_, r) in y.iter().enumerate().filter(|(j, _)| !to.contains(&Some(*j))) {
        out.push(format!("{label}: new in the chain is the size {}, {} +{} -{}, direction {}", or_none(&r.name), r.nominal.trim(), r.plus.trim(), r.minus.trim(), r.dir.trim()));
    }
}

fn told(v: &Verdict) -> String {
    let limit = v.range();
    let value = if v.found.is_empty() { String::new() } else { format!(", {}", v.found) };
    let why = if v.answer.why().is_empty() { String::new() } else { format!(". {}", v.answer.why()) };
    format!("{}{value}{}{why}", v.answer.word(), if limit.is_empty() { String::new() } else { format!(" (limit {limit})") })
}

/// The old run and the new one. Each is worked out here again with this version of Statics, so a difference comes from the
/// sheets and never from the program.
pub fn compare(old: &Sheet, was: &Now, new: &Sheet, is: &Now) -> Again {
    let mut changed = vec![];
    let mut say = |what: &str, x: &str, y: &str| {
        if x.trim() != y.trim() {
            changed.push(format!("{what}: from {} to {}", or_none(x), or_none(y)));
        }
    };
    let (mut a, mut b) = (old.made.clone(), new.made.clone());
    for (_, name, slot) in MADE {
        say(name, slot(&mut a), slot(&mut b));
    }
    let same = |s: Option<bool>| match s { None => "", Some(true) => "yes", Some(false) => "no" };
    say("The same in every direction", same(a.same), same(b.same));
    let part = |s: &Sheet| s.part.as_ref().map(|p| (p.file.clone(), p.sha256.clone())).unwrap_or_default();
    let (p, q) = (part(old), part(new));
    say("Part file", &p.0, &q.0);
    say("SHA-256 of the part", &p.1, &q.1);
    say("Title", &old.title, &new.title);
    say("Prepared by", &old.prepared, &new.prepared);
    say("Checked by", &old.by, &new.by);
    say("Approved by", &old.approved, &new.approved);

    let (x, y) = (&old.checks, &new.checks);
    let name = |c: &Check| c.name.trim().to_lowercase();
    let to = match_up(x, y, &[&|i, j| x[i].kind == y[j].kind && name(&x[i]) == name(&y[j]), &|i, j| x[i].kind == y[j].kind]);
    for (i, j) in to.iter().enumerate() {
        match j {
            Some(j) => check_changes((old, i), (new, *j), &new.label(*j), &mut changed),
            None => changed.push(format!("The calculation \"{}\" is no longer in the sheet", old.label(i))),
        }
    }
    (0..y.len()).filter(|j| !to.contains(&Some(*j))).for_each(|j| changed.push(format!("New in the sheet is the calculation \"{}\"", new.label(j))));

    // ---------- the verdicts, by calculation and name
    let (was, is) = (old.report(was, None), new.report(is, None));
    let place = |v: &Verdict| v.place.first().cloned().unwrap_or_default();
    let moved: BTreeMap<String, String> = to.iter().enumerate().filter_map(|(i, j)| Some((old.label(i), new.label((*j)?)))).collect();
    // The gap of a stack is called as the person calls it, so it is found by its place and not by that name.
    let stacks: Vec<String> = y.iter().enumerate().filter(|c| c.1.is_stack()).map(|(n, _)| new.label(n)).collect();
    let mut left: Vec<&Verdict> = is.verdicts.iter().collect();
    // A limit that was judged before and is not asked for any more is never fine by silence.
    let (mut pairs, mut lost) = (vec![], false);
    for v in &was.verdicts {
        // Of a calculation that is gone, nothing in the new run is meant, also when its number is taken by another one.
        let here = moved.get(&place(v)).cloned().or_else(|| (0..x.len()).all(|n| old.label(n) != place(v)).then(|| place(v)));
        let at = here.as_ref().and_then(|h| left.iter().position(|w| place(w) == *h && (w.what == v.what || stacks.contains(h) && w.least.is_some() == v.least.is_some() && w.most.is_some() == v.most.is_some())));
        let after = at.map(|n| left.remove(n));
        lost |= after.is_none() && !matches!(v.answer, Answer::NotChecked(_));
        let looser = after.is_some_and(|w| matches!((v.least, w.least), (Some(p), Some(q)) if q < p) || matches!((v.most, w.most), (Some(p), Some(q)) if q > p) || v.least.is_some() && w.least.is_none() || v.most.is_some() && w.most.is_none());
        pairs.push(Pair { place: here.unwrap_or_else(|| place(v)), what: v.what.clone(), before: Some(told(v)), after: after.map(told), turned: after.is_none_or(|w| w.answer.word() != v.answer.word()), looser });
    }
    pairs.extend(left.into_iter().map(|w| Pair { place: place(w), what: w.what.clone(), before: None, after: Some(told(w)), turned: true, looser: false }));
    pairs.sort_by_key(|p| !p.turned);

    let exit_code = match is.exit_code() { 0 if lost => 5, c => c };
    Again { changed, pairs, exit_code }
}
