//! Rows 38 and 39: a dimension scheme as a list. Every size is toleranced, basic or reference; every feature is located
//! along each direction once and only once; and each toleranced dimension is shown as limits, bilateral and unilateral.

use quarter_units::{number, Kind};

use crate::field::{self, Book};
use crate::job::{q, segs, Job};
use crate::shop::{fail, pass};
use crate::verdict::Check;

pub const HEADER: &str = "statics dimensions 1";
pub const END: &str = "end of the scheme";

#[derive(Clone, Copy)]
enum Tol {
    /// Lower and upper limit, mm, and the nominal size where one was written.
    Limits(f64, f64, Option<f64>),
    Basic(f64),
    Reference(f64),
    Bare(f64),
}

fn mm(line: usize, s: &str) -> Result<f64, String> {
    Ok(q("size", line, s, Kind::LENGTH)? * 1000.)
}

/// "50 mm +/- 0.1 mm", "50 mm +0.2 mm -0 mm", "49.9 mm to 50.1 mm", "50 mm basic", "50 mm reference", "50 mm".
fn spec(line: usize, s: &str) -> Result<Tol, String> {
    let s = s.trim();
    if let Some(v) = s.strip_suffix("basic") {
        return Ok(Tol::Basic(mm(line, v)?));
    }
    if let Some(v) = s.strip_suffix("reference") {
        return Ok(Tol::Reference(mm(line, v)?));
    }
    if let Some((a, b)) = s.split_once(" to ") {
        let (a, b) = (mm(line, a)?, mm(line, b)?);
        if b < a {
            return Err(format!("line {line}: the upper limit is below the lower one."));
        }
        return Ok(Tol::Limits(a, b, None));
    }
    if let Some((nom, t)) = s.split_once("+/-").or_else(|| s.split_once('±')) {
        let (n, t) = (mm(line, nom)?, mm(line, t)?);
        if t < 0. {
            return Err(format!("line {line}: a +/- tolerance is not below 0."));
        }
        return Ok(Tol::Limits(n - t, n + t, Some(n)));
    }
    if let Some((nom, rest)) = s.split_once(" +") {
        let Some((up, low)) = rest.split_once(" -") else { return Err(format!("line {line}: \"{s}\": write both sides, as in 50 mm +0.2 mm -0.1 mm.")) };
        let (n, up, low) = (mm(line, nom)?, mm(line, up)?, mm(line, low)?);
        if up < 0. || low < 0. {
            return Err(format!("line {line}: in +a -b both a and b are written without a further sign. For limits on one side use FROM to."));
        }
        return Ok(Tol::Limits(n - low, n + up, Some(n)));
    }
    Ok(Tol::Bare(mm(line, s)?))
}

struct Dim {
    line: usize,
    name: String,
    /// The two features, when it locates one from the other, and the direction.
    ends: Option<(String, String, String)>,
    kind: Tol,
}

fn forms(lo: f64, hi: f64) -> String {
    let (mid, half) = ((lo + hi) / 2., (hi - lo) / 2.);
    format!("limits {} to {} mm; bilateral {} +/- {} mm; unilateral {} +{} -0 mm or {} +0 -{} mm", number(lo), number(hi), number(mid), number(half), number(lo), number(hi - lo), number(hi), number(hi - lo))
}

pub fn run(text: &str) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "dimension scheme")?);
    let general = b.once("general tolerance")?.map(|g| {
        let v = g.1.trim().strip_prefix("+/-").or_else(|| g.1.trim().strip_prefix('±')).ok_or_else(|| format!("line {}: the general tolerance is +/- a length.", g.0))?;
        mm(g.0, v).and_then(|v| if v > 0. { Ok(v) } else { Err(format!("line {}: the general tolerance has to be above 0.", g.0)) })
    }).transpose()?;
    let mut features: Vec<(String, Vec<String>)> = vec![];
    for g in b.many("features") {
        let s = segs(&g.1);
        if s.len() < 3 {
            return Err(format!("line {}: features is DIRECTION; A; B; ... with two features or more.", g.0));
        }
        if features.iter().any(|f| f.0 == s[0]) {
            return Err(format!("line {}: the features of {} are listed twice.", g.0, s[0]));
        }
        let names: Vec<String> = s[1..].iter().map(|v| v.to_string()).collect();
        if (1..names.len()).any(|i| names[..i].contains(&names[i])) {
            return Err(format!("line {}: a feature is listed twice.", g.0));
        }
        features.push((s[0].into(), names));
    }
    let mut dims = vec![];
    for g in b.many("dimension") {
        let s = segs(&g.1);
        if s.len() != 5 {
            return Err(format!("line {}: a dimension is NAME; DIRECTION; FROM; TO; SIZE.", g.0));
        }
        let Some(f) = features.iter().find(|f| f.0 == s[1]) else { return Err(format!("line {}: no features line lists the direction {}.", g.0, s[1])) };
        for end in [s[2], s[3]] {
            if !f.1.iter().any(|x| x == end) {
                return Err(format!("line {}: {end} is not in the features of {}. Add it there, or fix the name.", g.0, s[1]));
            }
        }
        if s[2] == s[3] {
            return Err(format!("line {}: a dimension goes from one feature to another.", g.0));
        }
        dims.push(Dim { line: g.0, name: s[0].into(), ends: Some((s[1].into(), s[2].into(), s[3].into())), kind: spec(g.0, s[4])? });
    }
    for g in b.many("size") {
        let s = segs(&g.1);
        if s.len() != 2 {
            return Err(format!("line {}: a size of a feature (a diameter, a width) is NAME; SIZE.", g.0));
        }
        dims.push(Dim { line: g.0, name: s[0].into(), ends: None, kind: spec(g.0, s[1])? });
    }
    let datums: Vec<String> = b.many("datum").into_iter().map(|g| g.1.trim().to_string()).collect();
    for d in &datums {
        if !features.iter().any(|f| f.1.contains(d)) {
            return Err(format!("the datum {d} is in no features line."));
        }
    }
    // Only a position or a profile says where a feature is; flatness, roundness and the like do not.
    let mut located: Vec<String> = vec![];
    let mut geometric: Vec<String> = vec![];
    for g in b.many("geometric") {
        let s = segs(&g.1);
        if s.len() != 2 {
            return Err(format!("line {}: a geometric tolerance is FEATURE; what it says (such as position 0.1 to A B C).", g.0));
        }
        let what = s[1].to_lowercase();
        if what.starts_with("position") || what.starts_with("profile") {
            located.push(s[0].into());
        }
        geometric.push(s[0].into());
    }
    b.finish("general tolerance, features, datum, dimension, size, geometric")?;
    if dims.is_empty() {
        return Err("no dimension and no size is listed.".into());
    }
    let mut j = Job::new("Dimension scheme");

    // Row 38: how each is toleranced.
    for d in &dims {
        let what = d.ends.as_ref().map_or(d.name.clone(), |e| format!("{} ({}: {} to {})", d.name, e.0, e.1, e.2));
        match d.kind {
            Tol::Limits(lo, hi, _) => j.lines.push(format!("[toleranced] {what}: {}", forms(lo, hi))),
            Tol::Basic(v) => j.lines.push(format!("[basic] {what}: {} mm, theoretically exact; its tolerance comes from a geometric tolerance", number(v))),
            Tol::Reference(v) => j.lines.push(format!("[reference] ({what}: {} mm), for information, not made or inspected to it", number(v))),
            Tol::Bare(v) => match general {
                Some(g) => j.lines.push(format!("[general tolerance] {what}: {}", forms(v - g, v + g))),
                None => j.checks.push(fail(format!("{} has a tolerance", d.name), format!("line {}: {} mm with no tolerance, and no general tolerance is stated", d.line, number(v)))),
            },
        }
        if let (Tol::Reference(_), None) = (d.kind, &d.ends) {
            j.checks.push(fail(format!("{} has a tolerance", d.name), "a size of a feature given only as reference is not controlled at all".to_string()));
        }
        if let (Tol::Basic(_), None) = (d.kind, &d.ends) {
            if !located.contains(&d.name) {
                j.checks.push(fail(format!("{} has a tolerance", d.name), "a basic size with no profile or position tolerance of the same name is not controlled".to_string()));
            }
        }
    }

    // Row 39: along each direction, the toleranced and basic dimensions make a tree over the features.
    for (dir, names) in &features {
        let at = |n: &str| names.iter().position(|x| x == n).unwrap_or(0);
        // Each dimension that controls, as an edge: from, to, the dimension.
        let mut tree: Vec<Vec<(usize, f64, f64, usize)>> = vec![vec![]; names.len()];
        let mut group: Vec<usize> = (0..names.len()).collect();
        fn root(g: &mut [usize], mut i: usize) -> usize {
            while g[i] != i {
                g[i] = g[g[i]];
                i = g[i];
            }
            i
        }
        let path = |tree: &[Vec<(usize, f64, f64, usize)>], a: usize, c: usize| -> Option<Vec<(usize, f64, f64)>> {
            let mut seen = vec![None; tree.len()];
            let mut stack = vec![a];
            seen[a] = Some((a, 0.0, 0.0, 0));
            while let Some(u) = stack.pop() {
                for &(v, nominal, half, k) in &tree[u] {
                    if seen[v].is_none() {
                        seen[v] = Some((u, nominal, half, k));
                        stack.push(v);
                    }
                }
            }
            let mut out = vec![];
            let mut v = c;
            while v != a {
                let (u, nominal, half, k) = seen[v]?;
                out.push((k, nominal, half));
                v = u;
            }
            Some(out)
        };
        let mut doubled = false;
        for (k, d) in dims.iter().enumerate() {
            let Some((_, a, c)) = d.ends.as_ref().filter(|e| e.0 == *dir) else { continue };
            let (a, c) = (at(a), at(c));
            let (nominal, half) = match d.kind {
                Tol::Limits(lo, hi, _) => ((lo + hi) / 2., (hi - lo) / 2.),
                Tol::Basic(v) => (v, 0.),
                Tol::Bare(v) => (v, general.unwrap_or(0.)),
                Tol::Reference(_) => continue,
            };
            let (x, y) = (root(&mut group, a), root(&mut group, c));
            if x == y {
                let loop_: Vec<&str> = path(&tree, a, c).unwrap_or_default().iter().map(|p| dims[p.0].name.as_str()).collect();
                j.checks.push(fail(format!("{dir}: nothing is dimensioned twice"), format!("{} repeats what {} already fixes: make one of them reference", d.name, loop_.join(", "))));
                doubled = true;
                continue;
            }
            group[x] = y;
            tree[a].push((c, nominal, half, k));
            tree[c].push((a, -nominal, half, k));
        }
        if !doubled {
            j.checks.push(pass(format!("{dir}: nothing is dimensioned twice"), "no loop of toleranced or basic dimensions"));
        }
        let first = root(&mut group, 0);
        let loose: Vec<&str> = (0..names.len()).filter(|&i| root(&mut group, i) != first).map(|i| names[i].as_str()).collect();
        if loose.is_empty() {
            j.checks.push(pass(format!("{dir}: every feature is located"), format!("{} features, each from {}", names.len(), names[0])));
        } else {
            j.checks.push(fail(format!("{dir}: every feature is located"), format!("no toleranced or basic dimension ties {} to {}", loose.join(", "), names[0])));
        }
        // Where the ends of a basic dimension are: a datum, a feature with a position or profile tolerance, or one reached
        // from those by toleranced dimensions. A basic dimension itself carries no place from one feature to the next.
        // Only the first datum listed for this direction is the origin; a further datum has to be located like any feature.
        let origin = datums.iter().find(|d| names.contains(d));
        let mut held: Vec<bool> = names.iter().map(|n| origin == Some(n) || located.contains(n)).collect();
        loop {
            let mut more = false;
            for d in &dims {
                let Some(e) = d.ends.as_ref().filter(|e| e.0 == *dir) else { continue };
                if !matches!(d.kind, Tol::Limits(..)) && !(matches!(d.kind, Tol::Bare(_)) && general.is_some()) {
                    continue;
                }
                let (a, c) = (at(&e.1), at(&e.2));
                if held[a] != held[c] {
                    held[a] = true;
                    held[c] = true;
                    more = true;
                }
            }
            if !more {
                break;
            }
        }
        for d in &dims {
            let Some(e) = d.ends.as_ref().filter(|e| e.0 == *dir) else { continue };
            if !matches!(d.kind, Tol::Basic(_)) {
                continue;
            }
            let loose: Vec<&str> = [&e.1, &e.2].into_iter().filter(|n| !held[at(n)]).map(String::as_str).collect();
            if !loose.is_empty() {
                j.checks.push(fail(format!("{} has a tolerance", d.name), format!("basic, and {} has no position or profile tolerance, is not the first datum of the direction (datum = NAME) and is reached by no toleranced dimension", loose.join(" and "))));
            }
        }
        // Reference sizes must agree with what they follow from; and the stack from the first feature to each other one.
        for d in &dims {
            let (Tol::Reference(v), Some((_, a, c))) = (d.kind, d.ends.as_ref().filter(|e| e.0 == *dir)) else { continue };
            match path(&tree, at(a), at(c)) {
                None => j.checks.push(fail(format!("{} is only a reference", d.name), format!("nothing else fixes {a} to {c}, so it cannot be left as reference"))),
                Some(p) => {
                    // The sizes as written, each with the way the chain runs through it.
                    let sum: f64 = p.iter().map(|x| {
                        let written = match dims[x.0].kind {
                            Tol::Limits(lo, hi, n) => n.unwrap_or((lo + hi) / 2.),
                            Tol::Basic(v) | Tol::Bare(v) | Tol::Reference(v) => v,
                        };
                        if x.1 < 0. { -written } else { written }
                    }).sum();
                    if (sum.abs() - v.abs()).abs() > 1e-6 {
                        let name = format!("{} agrees with its chain", d.name);
                        let says = format!("it says {} mm, the chain gives {} mm", number(v), number(sum.abs()));
                        if p.iter().any(|x| matches!(dims[x.0].kind, Tol::Limits(_, _, None))) {
                            j.checks.push(Check::not_checked(name, format!("{says} from the middle of limits that were written without a nominal size.")));
                        } else {
                            j.checks.push(fail(name, says));
                        }
                    }
                }
            }
        }
        for i in 1..names.len() {
            let Some(p) = path(&tree, 0, i) else { continue };
            // A chain through a basic dimension has its tolerance elsewhere, so no worst case is told for it.
            if p.iter().any(|x| matches!(dims[x.0].kind, Tol::Basic(_))) {
                continue;
            }
            let half: f64 = p.iter().map(|x| x.2).sum();
            let sum: f64 = p.iter().map(|x| x.1).sum();
            j.lines.push(format!("[spread] {dir}: {} to {}: {} +/- {} mm worst case, over {}", names[0], names[i], number(sum), number(half), p.iter().map(|x| dims[x.0].name.as_str()).collect::<Vec<_>>().join(", ")));
        }
    }
    if features.is_empty() && dims.iter().all(|d| d.ends.is_none()) {
        j.checks.push(Check::not_checked("every feature is located", "no features line and no located dimension, so only the sizes were looked at."));
    }
    j.notes.push("The list is what you typed, not the drawing: a feature or a dimension that is on the drawing and not listed is not seen. FROM to TO is taken as the positive direction.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    crate::job::one_file("dimensions", argv, run)
}
