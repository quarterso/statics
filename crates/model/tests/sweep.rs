//! Over 300 made-up parts of two to four steps, on every kind of face. What each has to weigh comes from formulas of its
//! sketches and nowhere from a solid, and every step that does nothing has to say so.

use std::f64::consts::PI;

use quarter_model::{Doc, Engine};

struct Dice(u64);

impl Dice {
    fn unit(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
    /// To a tenth, as people draw.
    fn of(&mut self, lo: f64, hi: f64) -> f64 {
        ((lo + (hi - lo) * self.unit()) * 10.).round() / 10.
    }
    fn pick(&mut self, n: usize) -> usize {
        (self.unit() * n as f64) as usize % n
    }
}

/// A shape that fits into a circle of this radius round a place: its text, and its area.
fn shape(d: &mut Dice, room: f64, at: [f64; 2]) -> (String, f64) {
    let place = format!("at = [{}, {}]", at[0], at[1]);
    let turn = d.of(0., 90.);
    match d.pick(5) {
        0 => { let w = d.of(room * 0.6, room * 1.9); (format!("{{ circle = {w}, {place} }}"), PI * w * w / 4.) }
        1 => { let (a, b) = (d.of(room * 0.5, room * 1.3), d.of(room * 0.5, room * 1.3)); (format!("{{ rect = [{a}, {b}], {place}, turn = {turn} }}"), a * b) }
        2 => { let (l, w) = (d.of(room * 1.2, room * 1.9), d.of(room * 0.4, room * 0.9)); (format!("{{ slot = [{l}, {w}], {place}, turn = {turn} }}"), (l - w) * w + PI * w * w / 4.) }
        3 => { let w = d.of(room * 0.6, room * 1.6); (format!("{{ polygon = [6, {w}], {place}, turn = {turn} }}"), w * w * 3f64.sqrt() / 2.) }
        _ => {
            let (a, b) = (d.of(room * 0.6, room * 1.2), d.of(room * 0.6, room * 1.2));
            let (x, y) = (at[0] - a / 2., at[1] - b / 2.);
            (format!("{{ points = [[{x}, {y}], [{}, {y}], [{x}, {}]] }}", x + a, y + b), a * b / 2.)
        }
    }
}

fn step(name: &str, what: &str, on: &str, more: &str, shape: &str) -> String {
    format!("[[step]]\nname = \"{name}\"\ndo = \"{what}\"\non = \"{on}\"\n{more}\nshape = [{shape}]\n")
}

/// A face to draw on: the text so far, its volume, the name of the face, how far from its 0, 0 something may be, how much
/// room is around such a place, how thick the part is behind it, and how much is free in front when that has an end.
struct Face {
    text: String,
    volume: f64,
    on: String,
    within: [f64; 2],
    middle: [f64; 2],
    room: f64,
    behind: f64,
    /// A place low in the part where there is always material.
    solid: [f64; 2],
}

const KINDS: [&str; 10] = ["top", "bottom", "floor", "floor from the ground", "side", "drafted side", "end of a revolve", "shoulder of a revolve", "foot of a revolve", "floor of a hole"];

fn face(d: &mut Dice, kind: usize) -> Face {
    let (w, l, h) = (d.of(50., 90.), d.of(50., 90.), d.of(24., 40.));
    let block = step("Base", "extrude", "ground", &format!("by = {h}"), &format!("{{ rect = [{w}, {l}] }}"));
    let v = w * l * h;
    let solid = [2.5 - w / 2., 2.5 - l / 2.];
    let plain = |on: &str, within: [f64; 2], behind: f64| Face { text: block.clone(), volume: v, on: on.into(), within, middle: [0., 0.], room: 8., behind, solid };
    match kind {
        0 => plain("Base.top", [w / 2. - 9., l / 2. - 9.], h),
        1 => plain("Base.bottom", [w / 2. - 9., l / 2. - 9.], h),
        2 | 3 => {
            let (a, b, deep) = (d.of(26., w - 10.), d.of(26., l - 10.), d.of(3., h / 2.));
            let cut = step("Pocket", "cut", if kind == 2 { "Base.top" } else { "ground" }, &format!("by = {deep}"), &format!("{{ rect = [{a}, {b}] }}"));
            Face { text: block + &cut, volume: v - a * b * deep, on: "Pocket.top".into(), within: [a / 2. - 9., b / 2. - 9.], middle: [0., 0.], room: 8., behind: h - deep, solid }
        }
        4 => { let n = 1 + d.pick(4); let (along, through) = if n % 2 == 1 { (w, l) } else { (l, w) }; plain(&format!("Base.side {n}"), [along / 2. - 9., h / 2. - 9.], through) }
        5 => {
            let lean = [2., 5., 10., -3., -8.][d.pick(5)];
            let t = (lean as f64).to_radians().tan();
            let area = |z: f64| (w - 2. * z * t) * (l - 2. * z * t);
            let n = 1 + d.pick(4);
            // Simpson is exact for a frustum.
            let v = h / 6. * (area(0.) + 4. * area(h / 2.) + area(h));
            Face { text: step("Base", "extrude", "ground", &format!("by = {h}\ndraft = {lean}"), &format!("{{ rect = [{w}, {l}] }}")), volume: v, on: format!("Base.side {n}"), within: [if n % 2 == 1 { w } else { l } / 2. - 18., h / 2. - 9.], middle: [0., 0.], room: 8., behind: 20., solid }
        }
        6..=8 => {
            let (r, s, low, high) = (d.of(30., 45.), d.of(11., 14.), d.of(12., 20.), d.of(8., 20.));
            let shaft = format!("[[step]]\nname = \"Base\"\ndo = \"revolve\"\non = \"front\"\naround = \"y\"\nshape = [{{ points = [[0, 0], [{r}, 0], [{r}, {low}], [{s}, {low}], [{s}, {}], [0, {}]] }}]\n", low + high, low + high);
            let v = PI * (r * r * low + s * s * high);
            let (on, within, middle, room, behind) = match kind {
                6 => ("Base.side 5", [1.5, 1.5], [0., 0.], s - 3., low + high),
                7 => ("Base.side 3", [0.5, 2.], [(r + s) / 2., 0.], (r - s) / 2. - 1.5, low),
                _ => ("Base.side 1", [2., 2.], [0., 0.], s - 4., low + high),
            };
            Face { text: shaft, volume: v, on: on.into(), within, middle, room, behind, solid: [0., -22.] }
        }
        _ => {
            let (hole, deep) = (d.of(26., 34.), d.of(4., h / 2.));
            let text = block + &format!("[[step]]\nname = \"Seat\"\ndo = \"holes\"\non = \"Base.top\"\nsize = {hole}\ndepth = {deep}\nat = [[{}, {}]]\n", w / 2. - 22., -(l / 2. - 22.));
            Face { text, volume: v - PI * hole * hole / 4. * deep, on: "Seat.end".into(), within: [3., 3.], middle: [0., 0.], room: hole / 2. - 5.5, behind: h - deep, solid }
        }
    }
}

/// One part, and whether it weighs what it should and says what it should.
fn one(n: u64) -> Result<&'static str, String> {
    let mut d = Dice(0x9e37_79b9_7f4a_7c15 ^ (n + 1).wrapping_mul(0xbf58_476d_1ce4_e5b9));
    for _ in 0..8 {
        d.unit();
    }
    let kind = n as usize % KINDS.len();
    let f = face(&mut d, kind);
    let far = |k: usize, d: &mut Dice| f.middle[k] + d.of(-f.within[k].max(0.), f.within[k].max(0.));
    let at = [far(0, &mut d), far(1, &mut d)];
    let (text, area) = shape(&mut d, f.room, at);
    let (mut part, mut want, mut tell): (String, f64, Vec<String>) = (f.text.clone(), f.volume, vec![]);
    let count = part.matches("[[step]]").count();
    let deep = d.of(2., (f.behind - 2.).min(12.));
    let drafted = kind == 5;
    // On a drafted side nothing goes through, since how far it would go has no short formula.
    match d.pick(if drafted { 3 } else { 6 }) {
        0 => { part += &step("X", "cut", &f.on, &format!("by = {deep}"), &text); want -= area * deep; }
        1 => { part += &step("X", "extrude", &f.on, &format!("by = {deep}"), &text); want += area * deep; }
        2 => {
            let w = d.of(f.room * 0.5, f.room * 1.5);
            part += &format!("[[step]]\nname = \"X\"\ndo = \"holes\"\non = \"{}\"\nsize = {w}\ndepth = {deep}\nat = [[{}, {}]]\n", f.on, at[0], at[1]);
            want -= PI * w * w / 4. * deep;
        }
        3 => { part += &step("X", "cut", &f.on, "through = true", &text); want -= area * f.behind; }
        4 => { let roof = d.of(1., f.behind / 2.); part += &step("X", "cut", &f.on, &format!("through = true\nlift = -{roof}"), &text); want -= area * (f.behind - roof); }
        _ => {
            // A round cut that leans: as wide as drawn on its face.
            let (r, t) = (f.room * 0.7, d.of(1., 6.).to_radians().tan());
            let lean = t.atan().to_degrees();
            let s = r - deep * t;
            part += &step("X", "cut", &f.on, &format!("by = {deep}\ndraft = {lean}"), &format!("{{ circle = {}, at = [{}, {}] }}", 2. * r, at[0], at[1]));
            want -= PI * deep / 3. * (r * r + r * s + s * s);
        }
    }
    // Then one more step: beside the part, inside it, three in one sketch of which one is lost, or a row that runs off.
    let x = count;
    match d.pick(5) {
        0 => { part += &step("Miss", "cut", "ground", "through = true", "{ circle = 5, at = [300, 0] }"); tell.push(format!("{}: This cut removes no material.", x + 1)); }
        1 => { part += &step("In", "extrude", "ground", &format!("by = {}", d.of(0.5, 1.5)), &format!("{{ circle = 2, at = [{}, {}] }}", f.solid[0], f.solid[1])); tell.push(format!("{}: This step adds no material. It is inside the part.", x + 1)); }
        2 => {
            // Pegs on a tray far off, one of them over nothing.
            part += &step("Tray", "extrude", "ground", "by = 4", "{ rect = [60, 20], at = [200, 0] }");
            part += "[[step]]\nname = \"Three\"\ndo = \"cut\"\non = \"Tray.top\"\nthrough = true\nsketch = \"\"\"\npoint a 180 0\npoint b 200 0\npoint c 240 0\ncircle ca a 3\ncircle cb b 2\ncircle cc c 3\n\"\"\"\n";
            want += 60. * 20. * 4. - PI * 13. * 4.;
            tell.push(format!("{}: The part is in 2 separate pieces since this step.", x + 1));
            tell.push(format!("{}: cc removes no material.", x + 2));
        }
        3 => {
            let (n, gap) = (3 + d.pick(4), 12.);
            part += &step("Bar", "extrude", "ground", "by = 5", "{ rect = [50, 10], at = [200, 0] }");
            part += &format!("[[step]]\nname = \"H\"\ndo = \"cut\"\non = \"Bar.top\"\nthrough = true\nshape = [{{ circle = 4, at = [181, 0] }}]\n[[step]]\nname = \"Row\"\ndo = \"pattern\"\nsteps = [\"H\"]\nalong = [{gap}, 0, 0]\ncount = {n}\n");
            let on = (0..n).filter(|i| 181. + *i as f64 * gap < 225.).count();
            want += 2500. - PI * 4. * 5. * on as f64;
            tell.push(format!("{}: The part is in 2 separate pieces since this step.", x + 1));
            let off: Vec<String> = (on + 1..=n).map(|i| i.to_string()).collect();
            match off.len() { 0 => {} 1 => tell.push(format!("{}: Copy {} of H removes no material.", x + 3, off[0])), _ => tell.push(format!("{}: Copies {} of H remove no material.", x + 3, off.join(", "))) }
        }
        _ => {}
    }
    let part = format!("rules = 2\n{part}");
    let b = Engine::default().build(Doc::read(&part).map_err(|e| format!("{n}: {e}\n{part}"))?, false).1;
    let v = b.volume.unwrap_or(0.);
    let said: Vec<String> = b.notes.iter().map(|n| format!("{}: {}", n.0, n.1)).collect();
    if !b.wrong.is_empty() || (v - want).abs() > 1e-6 * want || said != tell {
        return Err(format!("{n}, {}: {v} and not {want} (off by {:.1e}), wrong {:?}\n  said {said:?}\n  and not {tell:?}\n{part}", KINDS[kind], (v - want).abs() / want, b.wrong));
    }
    Ok(KINDS[kind])
}

fn sweep(from: u64, to: u64) {
    let all: Vec<_> = (from..to).map(one).collect();
    let bad: Vec<&String> = all.iter().filter_map(|r| r.as_ref().err()).collect();
    println!("{} parts, {} of them right", all.len(), all.len() - bad.len());
    assert!(bad.is_empty(), "{} of {} are not what the sketch says:\n{}", bad.len(), all.len(), bad.iter().take(6).map(|b| b.as_str()).collect::<Vec<_>>().join("\n"));
}

#[test]
fn forty_parts() {
    sweep(0, 40);
}

/// `cargo test -p quarter-model --test sweep -- --ignored`: three minutes without optimisation.
#[test]
#[ignore = "takes minutes"]
fn and_a_hundred_and_forty_more() {
    sweep(40, 180);
}

#[test]
#[ignore = "takes minutes"]
fn and_as_many_again() {
    sweep(180, 330);
}
