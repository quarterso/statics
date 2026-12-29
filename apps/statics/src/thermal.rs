//! Row 142: a thermal resistance chain with parallel paths, each part held against its own limit: `statics thermal FILE.thermal [--json]`.
//!
//! The file (`Statics thermal 1` ... `end of the thermal`; a line that begins with # is a note) names nodes by what the person writes in
//! the lines, and has one line each of these, in any order:
//!   ambient: 40 C                 the temperature of the air, typed with its unit (K, C or F); a link to `ambient` ends there
//!   power: junction | 5 W         heat that a node turns into heat (once per node, more than 0)
//!   link: junction | case | 1.5 K/W   a thermal resistance between two nodes, typed with its unit (K/W or C/W), more than 0
//!   limit: junction | 125 C       the highest temperature that the part at a node may have
//! Links in a row make a chain (junction to case to sink to ambient); two links between the same nodes, or two ways from a node to the
//! air, are parallel paths and are worked together. Steady state only. Heat balance at each node (sum of (T - T_other) / R = P) is solved
//! exactly for all nodes at once, so heat from other parts on the same sink is in the sum. A node that has no way to the air, a name in a
//! power or limit line that no link has, a line twice, a blank, a word where a number goes or a missing unit refuses the file with its line.
//! A node that has power and no limit is Not checked. A limit passes when the temperature is at most the limit (exactly at it passes).
//! Also told: the resistance from each heat source to the air when it alone gives heat, and by how much all the powers together may be
//! multiplied before the first limit is reached. The resistances are values of data sheets or tests, at their own conditions: Statics
//! cannot check them, and they are used as typed. No radiation or air flow is worked; nothing here changes with temperature.

use std::collections::BTreeMap;

use quarter_units::{number, units, Kind};
use serde_json::json;

use crate::heat::{self, c};
use crate::margins::Say;
use crate::verdict::{self, bad, pretty, quantity, Check};

pub const HEADER: &str = "Statics thermal 1";
pub const END: &str = "end of the thermal";
pub const AMBIENT: &str = "ambient";
const MOST_SHOWN: usize = 200;

#[derive(Debug, Clone)]
pub struct Link {
    pub line: usize,
    pub a: usize,
    pub b: usize,
    pub r: f64,
}

#[derive(Debug, Clone)]
pub struct Net {
    pub title: String,
    pub ambient: f64,
    pub nodes: Vec<String>,
    pub power: Vec<Option<(f64, usize)>>,
    pub limit: Vec<Option<(f64, usize)>>,
    pub links: Vec<Link>,
}

fn split3(n: usize, v: &str, count: usize, what: &str) -> Result<Vec<String>, String> {
    let f: Vec<String> = v.split('|').map(|s| s.trim().to_string()).collect();
    if f.len() != count || f.iter().any(|s| s.is_empty()) {
        return Err(format!("line {n}: {what}"));
    }
    Ok(f)
}

pub fn parse(text: &str) -> Result<Net, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let lines: Vec<(usize, &str)> = text.lines().enumerate().map(|(n, l)| (n + 1, l.trim())).filter(|(_, l)| !l.is_empty() && !l.starts_with('#')).collect();
    let Some(first) = lines.first() else { return Err("the file is empty.".into()) };
    if first.1 != HEADER {
        return Err(format!("line {}: this is not a thermal file. It has to begin with the line \"{HEADER}\".", first.0));
    }
    if lines.len() < 2 || !lines[lines.len() - 1].1.eq_ignore_ascii_case(END) {
        return Err(format!("the file does not end with the line \"{END}\", so it may be cut."));
    }
    let (_, rk) = units("K/W").ok_or("internal: K/W")?;
    let (mut title, mut ambient) = (None::<String>, None::<f64>);
    let mut names: Vec<String> = vec![AMBIENT.to_string()];
    let index = |name: &str, names: &mut Vec<String>| -> usize {
        match names.iter().position(|n| n.to_lowercase() == name.to_lowercase()) {
            Some(i) => i,
            None => {
                names.push(name.to_string());
                names.len() - 1
            }
        }
    };
    let (mut links, mut powers, mut limits): (Vec<Link>, Vec<(usize, String, f64)>, Vec<(usize, String, f64)>) = (vec![], vec![], vec![]);
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    for (n, l) in &lines[1..lines.len() - 1] {
        let norm = l.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
        if let Some(prev) = seen.insert(norm, *n) {
            return Err(format!("line {n}: the same line is in line {prev} too. Nothing is counted twice."));
        }
        let Some(at) = l.find(':') else { return Err(format!("line {n}: \"{l}\" is not understood. Known lines: title, ambient, power, link, limit.")) };
        let key = l[..at].trim().to_lowercase();
        let val = l[at + 1..].trim();
        match key.as_str() {
            "title" => {
                if title.replace(val.to_string()).is_some() {
                    return Err(format!("line {n}: the title is there twice."));
                }
            }
            "ambient" => {
                if ambient.is_some() {
                    return Err(format!("line {n}: the ambient is there twice."));
                }
                ambient = Some(heat::temperature(val, None).map_err(|e| format!("line {n}: {e}"))?);
            }
            "power" => {
                let f = split3(*n, val, 2, "a power line has two fields: node | power (for example 5 W).")?;
                let p = quantity("the power", &f[1], Kind::POWER).map_err(|e| format!("line {n}: {e}"))?;
                if p <= 0. {
                    return Err(format!("line {n}: the power has to be more than 0. A 0 may mean that nobody entered it."));
                }
                if f[0].eq_ignore_ascii_case(AMBIENT) {
                    return Err(format!("line {n}: heat cannot be put into the ambient: it is the air, at the temperature of the ambient line."));
                }
                if powers.iter().any(|x| x.1.to_lowercase() == f[0].to_lowercase()) {
                    return Err(format!("line {n}: {} has a power twice. Add the two powers into one line.", f[0]));
                }
                powers.push((*n, f[0].clone(), p));
            }
            "limit" => {
                let f = split3(*n, val, 2, "a limit line has two fields: node | limit (for example 125 C).")?;
                let k = heat::temperature(&f[1], None).map_err(|e| format!("line {n}: {e}"))?;
                if limits.iter().any(|x| x.1.to_lowercase() == f[0].to_lowercase()) {
                    return Err(format!("line {n}: {} has two limits.", f[0]));
                }
                limits.push((*n, f[0].clone(), k));
            }
            "link" => {
                let f = split3(*n, val, 3, "a link line has three fields: node | node | resistance (for example 1.5 K/W).")?;
                let r = quantity("the resistance", &f[2], rk).map_err(|e| format!("line {n}: {e}"))?;
                if r <= 0. {
                    return Err(format!("line {n}: the resistance has to be more than 0. A blank is not 0 and 0 is not a resistance: take it from the data sheet or from a test."));
                }
                if f[0].eq_ignore_ascii_case(&f[1]) {
                    return Err(format!("line {n}: a link from {} to itself carries no heat.", f[0]));
                }
                let (a, b) = (index(&f[0], &mut names), index(&f[1], &mut names));
                links.push(Link { line: *n, a, b, r });
            }
            _ => return Err(format!("line {n}: \"{key}\" is not known. Known lines: title, ambient, power, link, limit.")),
        }
    }
    let ambient = ambient.ok_or("the line \"ambient: 40 C\" is missing. Nothing is taken for the air around the part.")?;
    if links.is_empty() {
        return Err("the file has no link line.".into());
    }
    if !links.iter().any(|l| l.a == 0 || l.b == 0) {
        return Err("no link goes to the ambient: the heat has nowhere to go. Name the last node of the chain and \"ambient\" in a link.".into());
    }
    let find = |name: &str| names.iter().position(|n| n.to_lowercase() == name.to_lowercase());
    let mut power: Vec<Option<(f64, usize)>> = vec![None; names.len()];
    let mut limit: Vec<Option<(f64, usize)>> = vec![None; names.len()];
    for (n, name, p) in &powers {
        let Some(i) = find(name) else { return Err(format!("line {n}: the node {name} has no link. Heat put into it has no way out.")) };
        power[i] = Some((*p, *n));
    }
    for (n, name, k) in &limits {
        let Some(i) = find(name) else { return Err(format!("line {n}: the node {name} has no link, so the limit is for a part that is not in the chain.")) };
        limit[i] = Some((*k, *n));
    }
    if powers.is_empty() {
        return Err("the file has no power line: no heat goes in, and every temperature would be the ambient.".into());
    }
    // Every node needs a way to the air.
    let mut reach = vec![false; names.len()];
    reach[0] = true;
    loop {
        let mut grew = false;
        for l in &links {
            if reach[l.a] != reach[l.b] {
                reach[l.a] = true;
                reach[l.b] = true;
                grew = true;
            }
        }
        if !grew {
            break;
        }
    }
    if let Some(i) = reach.iter().position(|r| !r) {
        return Err(format!("the node {} has no way to the ambient through the links. Its temperature cannot be worked out.", names[i]));
    }
    Ok(Net { title: title.unwrap_or_default(), ambient, nodes: names, power, limit, links })
}

/// The rise of every node over the air, in K, for the powers `p` (by node): the heat balance of all nodes at once.
fn rises(net: &Net, p: &[f64]) -> Option<Vec<f64>> {
    let n = net.nodes.len() - 1;
    let mut m = vec![vec![0.; n + 1]; n];
    for l in &net.links {
        let g = 1. / l.r;
        for (x, y) in [(l.a, l.b), (l.b, l.a)] {
            if x > 0 {
                m[x - 1][x - 1] += g;
                if y > 0 {
                    m[x - 1][y - 1] -= g;
                }
            }
        }
    }
    for i in 0..n {
        m[i][n] = p[i + 1];
    }
    for col in 0..n {
        let piv = (col..n).max_by(|a, b| m[*a][col].abs().total_cmp(&m[*b][col].abs()))?;
        if m[piv][col].abs() < 1e-300 {
            return None;
        }
        m.swap(col, piv);
        for row in 0..n {
            if row != col {
                let f = m[row][col] / m[col][col];
                if f != 0. {
                    for k in col..=n {
                        let v = m[col][k];
                        m[row][k] -= f * v;
                    }
                }
            }
        }
    }
    let mut out = vec![0.];
    out.extend((0..n).map(|i| m[i][n] / m[i][i]));
    Some(out)
}

pub struct Node {
    pub name: String,
    pub rise: f64,
    pub temp: f64,
    pub power: Option<f64>,
    pub limit: Option<f64>,
    pub r_alone: Option<f64>,
    pub check: Option<Check>,
}

pub struct Answer {
    pub nodes: Vec<Node>,
    pub scale: Option<f64>,
    pub parallel: Vec<String>,
}

pub fn work(net: &Net) -> Result<Answer, String> {
    let all: Vec<f64> = net.power.iter().map(|p| p.map_or(0., |x| x.0)).collect();
    let rise = rises(net, &all).ok_or("the heat balance cannot be solved.")?;
    let mut nodes = vec![];
    let mut scale: Option<f64> = None;
    for (i, name) in net.nodes.iter().enumerate().skip(1) {
        let temp = net.ambient + rise[i];
        let (power, limit) = (net.power[i].map(|x| x.0), net.limit[i].map(|x| x.0));
        let r_alone = if power.is_some() {
            let mut unit = vec![0.; net.nodes.len()];
            unit[i] = 1.;
            rises(net, &unit).map(|r| r[i])
        } else {
            None
        };
        let check = match (power, limit) {
            (_, Some(l)) => {
                let head = format!("{} C, {} K over the air", number(c(temp)), number(rise[i]));
                let room = l - net.ambient;
                // A limit below the air is passed with no heat at all: no factor on the powers can hold it.
                if room < 0. {
                    scale = Some(0.);
                } else if rise[i] > 0. {
                    scale = Some(scale.map_or(room / rise[i], |s: f64| s.min(room / rise[i])));
                }
                Some(Check::at_most(name, temp, l, "K", format!("{head}; limit {} C{}", number(c(l)), power.map_or(String::new(), |p| format!("; heat {} W", number(p))))))
            }
            (Some(p), None) => Some(Check::not_checked(name, format!("{} C with {} W: the part has no limit (a limit line), so nothing was held against it.", number(c(temp)), number(p)))),
            (None, None) => None,
        };
        nodes.push(Node { name: name.clone(), rise: rise[i], temp, power, limit, r_alone, check });
    }
    let mut parallel = vec![];
    for (k, l) in net.links.iter().enumerate() {
        if net.links[..k].iter().any(|o| (o.a, o.b) == (l.a, l.b) || (o.a, o.b) == (l.b, l.a)) {
            parallel.push(format!("{} and {} have more than one link (line {}): they are parallel paths and work together.", net.nodes[l.a], net.nodes[l.b], l.line));
        }
    }
    let mut ways: BTreeMap<usize, usize> = BTreeMap::new();
    for l in &net.links {
        for x in [l.a, l.b] {
            *ways.entry(x).or_insert(0) += 1;
        }
    }
    for (i, n) in ways {
        if i > 0 && n > 2 && !parallel.iter().any(|p| p.starts_with(&net.nodes[i])) {
            parallel.push(format!("{} has {n} links: the heat has more than one way on (parallel paths or a branch).", net.nodes[i]));
        }
    }
    Ok(Answer { nodes, scale, parallel })
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    let usage = "usage: statics thermal FILE.thermal [--json]\n";
    let a = match verdict::parse_args(argv, usage, &[]) {
        Ok(a) => a,
        Err(e) => return bad(e),
    };
    let text = match verdict::read_file(&a.file) {
        Ok(t) => t,
        Err(e) => return bad(e),
    };
    let net = match parse(&text) {
        Ok(n) => n,
        Err(e) => return bad(format!("{}: {e}", a.file)),
    };
    let ans = match work(&net) {
        Ok(x) => x,
        Err(e) => return bad(format!("{}: {e}", a.file)),
    };
    let checks: Vec<Check> = ans.nodes.iter().filter_map(|n| n.check.clone()).collect();
    let code = verdict::code(&checks);
    let notes = [
        "Method: steady heat flow through thermal resistances. The balance at every node (heat in = sum of (T - T_other) / R over its links) is solved for all nodes together, so parallel paths and heat from other parts on the same node are in the sum.",
        "The resistances and limits are the values that were typed, from a data sheet or a test, at their own conditions. Nothing changes with temperature or air flow, and no heating up over time or radiation is worked.",
    ];
    let rank = |n: &Node| match n.check.as_ref().map(|c| c.say) {
        Some(Say::Fail) => 0,
        Some(Say::NotChecked) => 1,
        Some(Say::Pass) => 2,
        None => 3,
    };
    let mut order: Vec<&Node> = ans.nodes.iter().collect();
    order.sort_by(|x, y| rank(*x).cmp(&rank(*y)).then(x.check.as_ref().and_then(|c| c.margin).unwrap_or(f64::INFINITY).total_cmp(&y.check.as_ref().and_then(|c| c.margin).unwrap_or(f64::INFINITY))));
    if a.json {
        let nodes: Vec<_> = order
            .iter()
            .map(|n| json!({"node": n.name, "temperature_c": c(n.temp), "rise_k": n.rise, "power_w": n.power, "limit_c": n.limit.map(c), "result": n.check.as_ref().map(|c| verdict::word(c.say)), "margin_k": n.check.as_ref().and_then(|c| c.margin),
                "not_checked": n.check.as_ref().filter(|c| c.say == Say::NotChecked).map(|c| c.detail.clone()), "resistance_to_ambient_alone_k_per_w": n.r_alone}))
            .collect();
        let v = json!({"result": verdict::result_word(code), "exit": code, "title": net.title, "ambient_c": c(net.ambient), "nodes": nodes, "powers_may_be_multiplied_by": ans.scale, "parallel": ans.parallel, "notes": notes});
        return pretty(&v, code);
    }
    let (fails, open) = (checks.iter().filter(|c| c.say == Say::Fail).count(), checks.iter().filter(|c| c.say == Say::NotChecked).count());
    let mut t = format!("Thermal chain{}, ambient {} C, {} nodes, {} links: {fails} fail, {open} not checked, {} pass\n", if net.title.is_empty() { String::new() } else { format!(" \"{}\"", net.title) }, number(c(net.ambient)), ans.nodes.len(), net.links.len(), checks.len() - fails - open);
    for n in order.iter().take(MOST_SHOWN) {
        match &n.check {
            Some(ck) => t += &verdict::check_line(ck),
            None => t += &format!("[no limit asked] {}: {} C, {} K over the air\n", n.name, number(c(n.temp)), number(n.rise)),
        }
        if let Some(r) = n.r_alone {
            t += &format!("    resistance from {} to the air when its heat goes alone: {} K/W\n", n.name, number(r));
        }
    }
    match ans.scale {
        Some(s) if s <= 0. => t += "A limit is not above the air around the parts: no power at all can be allowed.\n",
        Some(s) => t += &format!("All the powers together may be multiplied by {} before the first limit is reached ({}).\n", number(s), if s >= 1. { "room left" } else { "so they are too high" }),
        None => t += "No part with a limit gets warmer: no factor on the powers can be told.\n",
    }
    ans.parallel.iter().for_each(|p| t += &format!("Note: {p}\n"));
    notes.iter().for_each(|n| t += &format!("{n}\n"));
    (t, String::new(), code)
}
