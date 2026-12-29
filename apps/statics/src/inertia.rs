//! Row 230: the inertia of a whole vehicle from the list of its items: total mass, centre of mass, the inertia about the
//! centre and about its principal axes: `statics inertia ITEMS.csv --products integral|tensor [--ixx-max "500 kg*m2"] ...`.
//!
//! Columns: item, qty, mass, x, y, z, ixx, iyy, izz, ixy, ixz, iyz. The six inertias of an item are about its own centre of
//! mass, along the axes of the vehicle, for one piece. Units are in the cells or in the headings, "mass (kg)". A blank cell
//! is never 0: an item that is small enough for a point has its zeros typed. The last line is `end of the items`.
//! Products of inertia are written with two signs in practice. `integral`: Ixy = + sum m x y. `tensor`: Ixy = - sum m x y.

use quarter_units::{number, read, Kind};

use crate::job::Job;
use crate::shop::pass;
use crate::tab;
use crate::verdict::{bad, parse_args, quantity, read_file, Check};

pub const END: &str = "end of the items";
const MOI: Kind = Kind([1, 2, 0, 0, 0]);
const USAGE: &str = "usage: statics inertia ITEMS.csv --products integral|tensor [--ixx-min I] [--ixx-max I] [--iyy-min I] [--iyy-max I] [--izz-min I] [--izz-max I] [--json]";
const COLUMNS: [(&str, &[&str]); 12] = [
    ("item", &["item", "part", "name", "partnumber"]),
    ("qty", &["qty", "quantity", "count"]),
    ("mass", &["mass", "unitmass"]),
    ("x", &["x", "xcg"]),
    ("y", &["y", "ycg"]),
    ("z", &["z", "zcg"]),
    ("ixx", &["ixx"]),
    ("iyy", &["iyy"]),
    ("izz", &["izz"]),
    ("ixy", &["ixy"]),
    ("ixz", &["ixz"]),
    ("iyz", &["iyz"]),
];

type Matrix = [[f64; 3]; 3];

/// The three eigenvalues of a symmetric matrix, the smallest first (Jacobi turns).
pub fn principal(mut a: Matrix) -> [f64; 3] {
    for _ in 0..60 {
        for (p, q) in [(0usize, 1usize), (0, 2), (1, 2)] {
            if a[p][q] == 0. {
                continue;
            }
            let th = 0.5 * (2. * a[p][q]).atan2(a[q][q] - a[p][p]);
            let (s, c) = th.sin_cos();
            // R has columns (c, -s) and (s, c) in the plane p, q: a = R' a R.
            for row in a.iter_mut() {
                let (x, y) = (row[p], row[q]);
                row[p] = c * x - s * y;
                row[q] = s * x + c * y;
            }
            let (rp, rq) = (a[p], a[q]);
            for k in 0..3 {
                a[p][k] = c * rp[k] - s * rq[k];
                a[q][k] = s * rp[k] + c * rq[k];
            }
            a[p][q] = 0.;
            a[q][p] = 0.;
        }
    }
    let mut e = [a[0][0], a[1][1], a[2][2]];
    e.sort_by(f64::total_cmp);
    e
}

/// Real mass has no negative principal inertia, and none is over the sum of the other two.
fn real(m: Matrix) -> bool {
    let e = principal(m);
    let slack = 1e-6 * e[2].abs();
    e[0] >= -slack && e[2] <= e[0] + e[1] + slack
}

/// `sign` is 1 for products typed as elements of the tensor, -1 for integrals.
pub fn roll(text: &str, sign: f64) -> Result<Job, String> {
    let t = tab::read_with(text, END, "items list", &COLUMNS, |c| match c {
        "mass" => &[Kind::MASS],
        "x" | "y" | "z" => &[Kind::LENGTH],
        "item" | "qty" => &[],
        _ => &[MOI],
    })?;
    for (n, c) in COLUMNS.iter().enumerate() {
        if t.at[n].is_none() && c.0 != "qty" {
            return Err(format!("the column \"{}\" is missing. Enter 0 with its unit where an item has none.", c.0));
        }
    }
    let mut j = Job::new("Inertia of the vehicle");
    let mut rows: Vec<(f64, [f64; 3], Matrix)> = vec![];
    let mut open = 0usize;
    for r in &t.rows {
        let cell = |n: usize, kind: Kind| -> Result<f64, String> {
            let c = t.cell(r, n);
            if c.is_empty() {
                return Err(format!("{} is blank", COLUMNS[n].0));
            }
            if c.contains(',') {
                return Err(format!("{} \"{c}\" has a comma", COLUMNS[n].0));
            }
            let plain = t.units.get(n).and_then(|u| u.as_deref()).unwrap_or("");
            // A plain number with no unit in its cell or heading is refused by the reader: its kind does not fit.
            read(c, kind, plain).map_err(|e| format!("{} \"{c}\": {e}", COLUMNS[n].0))
        };
        let one = || -> Result<(f64, [f64; 3], Matrix), String> {
            let qty = if t.at[1].is_none() { 1. } else { t.cell(r, 1).parse::<f64>().ok().filter(|q| *q >= 1. && q.fract() == 0. && *q <= 1e6).ok_or("qty is not a whole number of 1 or more")? };
            let m = cell(2, Kind::MASS)?;
            if m <= 0. {
                return Err("the mass is not more than 0".into());
            }
            let at = [cell(3, Kind::LENGTH)?, cell(4, Kind::LENGTH)?, cell(5, Kind::LENGTH)?];
            let (xy, xz, yz) = (sign * cell(9, MOI)?, sign * cell(10, MOI)?, sign * cell(11, MOI)?);
            let own = [[cell(6, MOI)?, xy, xz], [xy, cell(7, MOI)?, yz], [xz, yz, cell(8, MOI)?]];
            if !real(own) {
                return Err("no real body has these six inertias: check the units, the axes and the sign of the products".into());
            }
            Ok((qty * m, at, own.map(|l| l.map(|v| v * qty))))
        };
        match one() {
            Ok(x) => rows.push(x),
            Err(why) => {
                open += 1;
                let name = t.cell(r, 0);
                j.checks.push(Check::not_checked(format!("line {}, {}", r.line, if name.is_empty() { "no name" } else { name }), format!("{why}.")));
            }
        }
    }
    if rows.is_empty() {
        return Err("no item is complete, so there is no inertia.".into());
    }
    let mass: f64 = rows.iter().map(|r| r.0).sum();
    let mut c = [0f64; 3];
    for (m, at, _) in &rows {
        for k in 0..3 {
            c[k] += m * at[k] / mass;
        }
    }
    let mut total: Matrix = [[0.; 3]; 3];
    for (m, at, own) in &rows {
        let d = [at[0] - c[0], at[1] - c[1], at[2] - c[2]];
        let r2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
        for p in 0..3 {
            for q in 0..3 {
                total[p][q] += own[p][q] + m * (if p == q { r2 } else { 0. } - d[p] * d[q]);
            }
        }
    }
    let part = if open > 0 { ", complete items only" } else { "" };
    j.value(format!("mass{part}"), mass, "kg");
    for (k, n) in ["x", "y", "z"].iter().enumerate() {
        j.value(format!("centre {n}{part}"), c[k] * 1e3, "mm");
    }
    for (n, p, q) in [("Ixx", 0usize, 0usize), ("Iyy", 1, 1), ("Izz", 2, 2)] {
        j.value(format!("{n}{part}"), total[p][q], "kg·m²");
    }
    for (n, p, q) in [("Ixy", 0usize, 1usize), ("Ixz", 0, 2), ("Iyz", 1, 2)] {
        // Added to 0, so that a -0 is not shown.
        j.value(format!("{n}{part}"), sign * total[p][q] + 0., "kg·m²");
    }
    for (k, v) in principal(total).iter().enumerate() {
        j.value(format!("principal inertia {}{part}", k + 1), *v, "kg·m²");
    }
    if open == 0 {
        j.checks.push(pass("every item counted", format!("{} items", rows.len())));
    }
    if t.at[1].is_none() {
        j.notes.push("There is no quantity column: each item counts once.".into());
    }
    j.notes.push(format!("Inertia about the centre of mass, along the axes of the list. Products are {}. The pieces of a quantity are in one place.", if sign < 0. { "integrals, Ixy = + sum m x y" } else { "elements of the tensor, Ixy = - sum m x y" }));
    j.notes.push("The inertias of an item have to be about its own centre of mass and along these axes: a list cannot show it. Fluids that move are taken as solid.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    const LIMITS: [(&str, &str, bool); 6] = [("--ixx-min", "Ixx", false), ("--ixx-max", "Ixx", true), ("--iyy-min", "Iyy", false), ("--iyy-max", "Iyy", true), ("--izz-min", "Izz", false), ("--izz-max", "Izz", true)];
    let mut keys = vec!["--products"];
    keys.extend(LIMITS.iter().map(|l| l.0));
    let a = match parse_args(argv, USAGE, &keys) { Ok(a) => a, Err(e) => return bad(e) };
    let sign = match a.get("--products") {
        Some("integral") => -1.,
        Some("tensor") => 1.,
        Some(o) => return bad(format!("--products is integral or tensor, not \"{o}\".")),
        None => return bad(format!("say the sign of the products of inertia: --products integral if Ixy = + sum m x y, --products tensor if Ixy = - sum m x y.\n{USAGE}")),
    };
    let mut j = match read_file(&a.file).and_then(|t| roll(&t, sign).map_err(|e| format!("{}: {e}", a.file))) { Ok(j) => j, Err(e) => return bad(e) };
    for (key, name, upper) in LIMITS {
        let Some(s) = a.get(key) else { continue };
        let limit = match quantity(key, s, MOI) { Ok(v) => v, Err(e) => return bad(e) };
        let label = format!("{name} {}", if upper { "upper limit" } else { "lower limit" });
        match j.value_of(name) {
            Some(v) if upper => j.at_most(&label, v, Some(limit), "kg·m²"),
            Some(v) => j.at_least(&label, v, Some(limit), "kg·m²"),
            // With an item left out the name of the value says so, and no limit is judged on it.
            None => j.checks.push(Check::not_checked(label, format!("not every item was counted, limit {} kg·m²", number(limit)))),
        }
    }
    j.out(a.json)
}
