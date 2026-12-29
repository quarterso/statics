//! Row 109: a branch of a design to try an idea, and its way back:
//!
//! ```text
//! statics branch new FOLDER BRANCH                      a copy of the folder to work in
//! statics branch status BRANCH FOLDER                   what changed on each side since, and what would clash
//! statics branch merge BRANCH FOLDER --who NAME         takes the changes of the branch over into the folder
//! ```
//! The copy keeps what the folder was when it was made (BRANCH/.quarter/base). A merge compares three: that, the branch and the folder. A file that only one side changed is taken from that side. A text file that
//! both changed is merged line by line, and two changes of one place, or of lines that touch, are a clash: then nothing at all is written. What the folder was is saved as a version first, and
//! `statics versions back` brings it again. Files that are no text, such as STEP and pictures, are never merged inside.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

use quarter_versions::Store;

use crate::job::Job;
use crate::shop::{fail, pass, replace};
use crate::verdict::bad;

const USAGE: &str = "usage: statics branch new FOLDER BRANCH\n       statics branch status BRANCH FOLDER [--json]\n       statics branch merge BRANCH FOLDER --who NAME [--json]";
const BASE: &str = ".quarter/base";
/// The largest file, and the most files, that a branch takes.
const LARGEST: u64 = 1 << 28;
const MOST: usize = 5000;

type Files = BTreeMap<String, Vec<u8>>;

/// Every file under a folder, but not what the suite keeps there itself. A link is refused: what it leads to is not part of the folder.
fn files(root: &Path) -> Result<Files, String> {
    fn walk(root: &Path, at: &Path, out: &mut Files) -> Result<(), String> {
        let list = std::fs::read_dir(at).map_err(|e| format!("{}: {e}", at.display()))?;
        for e in list {
            let e = e.map_err(|e| format!("{}: {e}", at.display()))?;
            let (p, kind) = (e.path(), e.file_type().map_err(|e| e.to_string())?);
            if e.file_name() == ".quarter" || e.file_name() == ".git" {
                continue;
            }
            if kind.is_symlink() {
                return Err(format!("{} is a link, which is not followed.", p.display()));
            }
            if kind.is_dir() {
                walk(root, &p, out)?;
            } else {
                let name = p.strip_prefix(root).ok().and_then(Path::to_str).ok_or_else(|| format!("{}: the name is no UTF-8 text.", p.display()))?.replace('\\', "/");
                out.insert(name, quarter_report::read_file(&p, LARGEST).map_err(|e| format!("{}: {e}", p.display()))?);
                if out.len() > MOST {
                    return Err(format!("the folder has more than {MOST} files."));
                }
            }
        }
        Ok(())
    }
    if !std::fs::symlink_metadata(root).is_ok_and(|m| m.is_dir()) {
        return Err(format!("{} is not a folder.", root.display()));
    }
    let mut out = Files::new();
    walk(root, root, &mut out)?;
    Ok(out)
}

fn put(root: &Path, all: &Files) -> Result<(), String> {
    for (n, b) in all {
        let p = under(root, n)?;
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
        }
        crate::shop::write_new(&p, b)?;
    }
    Ok(())
}

fn under(root: &Path, name: &str) -> Result<PathBuf, String> {
    let p = Path::new(name);
    if p.components().all(|c| matches!(c, Component::Normal(_))) { Ok(root.join(p)) } else { Err(format!("{name} leads out of the folder.")) }
}

/// The lines that two texts share, in order, as pairs of their places (the longest such row).
fn shared(a: &[&str], b: &[&str]) -> Vec<(usize, usize)> {
    let front = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let back = a[front..].iter().rev().zip(b[front..].iter().rev()).take_while(|(x, y)| x == y).count();
    let (p, q) = (&a[front..a.len() - back], &b[front..b.len() - back]);
    let w = q.len() + 1;
    let mut t = vec![0u32; (p.len() + 1) * w];
    for i in (0..p.len()).rev() {
        for k in (0..q.len()).rev() {
            t[i * w + k] = if p[i] == q[k] { t[(i + 1) * w + k + 1] + 1 } else { t[(i + 1) * w + k].max(t[i * w + k + 1]) };
        }
    }
    let mut out: Vec<(usize, usize)> = (0..front).map(|i| (i, i)).collect();
    let (mut i, mut k) = (0, 0);
    while i < p.len() && k < q.len() {
        if p[i] == q[k] {
            out.push((front + i, front + k));
            (i, k) = (i + 1, k + 1);
        } else if t[(i + 1) * w + k] >= t[i * w + k + 1] {
            i += 1;
        } else {
            k += 1;
        }
    }
    out.extend((0..back).map(|i| (a.len() - back + i, b.len() - back + i)));
    out
}

/// Three texts to one, or the lines of the first (from 1) at which both sides changed something.
pub fn merge(base: &str, one: &str, two: &str) -> Result<String, Vec<usize>> {
    // Each line with its own end, so that nothing about the ends is changed.
    let (or, ar, br): (Vec<&str>, Vec<&str>, Vec<&str>) = (base.split_inclusive('\n').collect(), one.split_inclusive('\n').collect(), two.split_inclusive('\n').collect());
    // Too many lines for the table: say so as a clash of the whole.
    if or.len().max(1) * ar.len().max(br.len()) > 40_000_000 {
        return Err(vec![1]);
    }
    let in_a: BTreeMap<usize, usize> = shared(&or, &ar).into_iter().collect();
    let in_b: BTreeMap<usize, usize> = shared(&or, &br).into_iter().collect();
    let (mut out, mut clash) = (String::new(), vec![]);
    // Where each text has got to.
    let (mut i, mut x, mut y) = (0, 0, 0);
    loop {
        // The next line of the base that both sides still have. Between here and there something changed.
        let next = (i..or.len()).find(|n| in_a.contains_key(n) && in_b.contains_key(n));
        let (n, p, q) = next.map_or((or.len(), ar.len(), br.len()), |n| (n, in_a[&n], in_b[&n]));
        let (was, left, right) = (&or[i..n], &ar[x..p], &br[y..q]);
        if left == was {
            out += &right.concat();
        } else if right == was || left == right {
            out += &left.concat();
        } else {
            clash.push(i + 1);
        }
        if next.is_none() {
            break;
        }
        out += or[n];
        (i, x, y) = (n + 1, p + 1, q + 1);
    }
    if clash.is_empty() { Ok(out) } else { Err(clash) }
}

enum Fate {
    /// The new content, or none for a file that goes.
    Take(Option<Vec<u8>>, &'static str),
    Clash(String),
}

/// What comes of each file that differs from the base on the side of the branch.
fn plan(base: &Files, branch: &Files, folder: &Files) -> BTreeMap<String, Fate> {
    let names: BTreeSet<&String> = base.keys().chain(branch.keys()).chain(folder.keys()).collect();
    let mut out = BTreeMap::new();
    for n in names {
        let (o, b, f) = (base.get(n), branch.get(n), folder.get(n));
        // Nothing to take over: the branch left it as it was, or both sides came to the same.
        if b == o || b == f {
            continue;
        }
        let fate = if f == o {
            Fate::Take(b.cloned(), if b.is_none() { "removed by the branch" } else if o.is_none() { "new from the branch" } else { "changed by the branch" })
        } else {
            match (o, b, f) {
                (Some(o), Some(b), Some(f)) => match (std::str::from_utf8(o), std::str::from_utf8(b), std::str::from_utf8(f)) {
                    _ if quarter_solid::reads(n) => Fate::Clash("both sides changed this model, and a model is not merged inside".into()),
                    (Ok(o), Ok(b), Ok(f)) if !o.contains('\0') => match merge(o, f, b) {
                        Err(l) => Fate::Clash(format!("both sides changed it at line {} of the start", l.iter().map(usize::to_string).collect::<Vec<_>>().join(", "))),
                        // Two sides can add the same name in two places: the part has to be one that can be read.
                        Ok(t) => match n.ends_with(".part").then(|| quarter_part::Doc::read(&t)) {
                            Some(Err(e)) => Fate::Clash(format!("merged line by line it is no part any more: {e}")),
                            _ => Fate::Take(Some(t.into_bytes()), "merged, changed by both sides"),
                        },
                    },
                    _ => Fate::Clash("both sides changed it, and it is no text".into()),
                },
                (None, ..) => Fate::Clash("both sides made a file of this name, and they differ".into()),
                _ => Fate::Clash("one side removed it and the other changed it".into()),
            }
        };
        out.insert(n.clone(), fate);
    }
    out
}

fn run(argv: &[String]) -> Result<(String, String, i32), String> {
    let (mut js, mut who, mut words) = (false, None::<&String>, vec![]);
    let mut it = argv.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--json" => js = true,
            "--who" if who.is_none() => who = Some(it.next().ok_or(USAGE)?),
            f if f.starts_with("--") => return Err(USAGE.into()),
            _ => words.push(a.as_str()),
        }
    }
    let [verb, one, two] = words[..] else { return Err(USAGE.into()) };
    let (one, two) = (Path::new(one), Path::new(two));
    if verb == "new" {
        let all = files(one)?;
        if all.is_empty() {
            return Err(format!("{} holds no file.", one.display()));
        }
        // A branch inside of its own folder would be part of the next one.
        let home = one.canonicalize().map_err(|e| format!("{}: {e}", one.display()))?;
        let above = two.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
        if above.canonicalize().map_err(|e| format!("{}: {e}", above.display()))?.starts_with(&home) {
            return Err("the branch cannot lie inside of the folder.".into());
        }
        std::fs::create_dir(two).map_err(|e| format!("{} was not made: {e}", two.display()))?;
        put(two, &all)?;
        put(&two.join(BASE), &all)?;
        return Ok((format!("branch {} with {} files\n", two.display(), all.len()), String::new(), 0));
    }
    if verb != "status" && verb != "merge" {
        return Err(USAGE.into());
    }
    let (branch, folder) = (one, two);
    let base = files(&branch.join(BASE)).map_err(|_| format!("{} is no branch: it does not hold what it was made from.", branch.display()))?;
    let (b, f) = (files(branch)?, files(folder)?);
    let plan = plan(&base, &b, &f);
    let mut j = Job::new(format!("{verb} of {} into {}", branch.display(), folder.display()));
    for n in base.keys().chain(f.keys()).collect::<BTreeSet<_>>() {
        if base.get(n) != f.get(n) && !plan.contains_key(n) {
            j.lines.push(format!("[stays] {n}: changed in the folder only"));
        }
    }
    let mut clashes = 0;
    for (n, p) in &plan {
        match p {
            Fate::Take(_, what) => j.lines.push(format!("[takes] {n}: {what}")),
            Fate::Clash(why) => {
                clashes += 1;
                j.checks.push(fail(n.clone(), format!("{why}.")));
            }
        }
    }
    j.value("files that the branch changes", plan.len() as f64, "");
    let name = "the branch goes into the folder";
    if clashes > 0 {
        j.checks.push(fail(name, format!("{clashes} files clash. Settle each in the branch, as the folder has it or as both should be. Nothing was written.")));
        return Ok(j.out(js));
    }
    if verb == "status" || plan.is_empty() {
        j.checks.push(pass(name, if plan.is_empty() { "there is nothing to take over" } else { "without a clash" }));
        return Ok(j.out(js));
    }
    let who = who.map(|w| w.trim()).filter(|w| !w.is_empty()).ok_or_else(|| format!("--who NAME says who merges.\n{USAGE}"))?;
    let store = Store::new(folder);
    if let Some(v) = store.save(&format!("before the merge of {}", branch.display()), who)? {
        // A file that the store left out could not be brought back.
        if let Some(l) = v.left.iter().find(|l| plan.keys().any(|n| l.contains(n.as_str()))) {
            return Err(format!("{l}: it could not be saved first, so nothing was merged."));
        }
        j.lines.push(format!("the folder as it was is version {}", v.id));
    }
    for (n, p) in &plan {
        let Fate::Take(new, _) = p else { continue };
        let at = under(folder, n)?;
        match new {
            None => std::fs::remove_file(&at).map_err(|e| format!("{n} was not removed: {e}"))?,
            Some(b) => {
                if let Some(d) = at.parent() {
                    std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
                }
                replace(&at, b).map_err(|e| format!("{n} was not written: {e}. The version from before holds the folder as it was."))?;
            }
        }
    }
    store.save(&format!("merge of {}", branch.display()), who)?;
    // The folder has all of the branch now, so only what the branch changes from here on is new.
    let old = branch.join(BASE);
    std::fs::remove_dir_all(&old).map_err(|e| format!("{}: {e}", old.display()))?;
    put(&old, &b)?;
    j.checks.push(pass(name, format!("{} files, saved as a version by {who}", plan.len())));
    j.notes.push("Lines that merge without a clash can still not belong together: work the part and its sheets again. The branch itself keeps its own files: make a new one to go on from the merged folder.".into());
    Ok(j.out(js))
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    run(argv).unwrap_or_else(bad)
}
