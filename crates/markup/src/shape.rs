//! What a mark looks like on a page of a given size, as plain lines. A window and a picture draw the same ones.

use crate::{At, Mark, Marks, Shape, Standing};

type P = [f64; 2];

/// How far apart two places are on the paper, in the unit of the page's size. Times the scale of the drawing it is the
/// real length, as good as a ruler on the sheet: a printed size always wins.
pub fn paper_length(from: At, to: At, page: P) -> f64 {
    ((to[0] - from[0]) * page[0]).hypot((to[1] - from[1]) * page[1])
}

fn head(from: P, tip: P, s: f64) -> Vec<P> {
    let (x, y) = (from[0] - tip[0], from[1] - tip[1]);
    let l = x.hypot(y).max(1e-9);
    let k = (1.2 * s).min(l / 2.) / l;
    let side = |a: f64| [tip[0] + k * (x * a.cos() - y * a.sin()), tip[1] + k * (x * a.sin() + y * a.cos())];
    vec![side(0.4), tip, side(-0.4)]
}

/// The lines of a mark on a page of this size, with letters of height `s` in the same unit.
pub fn strokes(m: &Mark, page: P, s: f64) -> Vec<Vec<P>> {
    let on = |a: At| [a[0] * page[0], a[1] * page[1]];
    let frame = |a: P, b: P| vec![a, [b[0], a[1]], b, [a[0], b[1]], a];
    match m.shape {
        Shape::Note { at } => {
            let p = on(at);
            vec![frame([p[0] - s * 0.3, p[1] - s * 0.3], [p[0] + s * 0.3, p[1] + s * 0.3])]
        }
        Shape::Arrow { from, to } => vec![vec![on(from), on(to)], head(on(from), on(to), s)],
        Shape::Size { from, to } => {
            let (a, b) = (on(from), on(to));
            let l = (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-9);
            let (x, y) = (-(b[1] - a[1]) / l * s * 0.8, (b[0] - a[0]) / l * s * 0.8);
            let end = |p: P| vec![[p[0] - x, p[1] - y], [p[0] + x, p[1] + y]];
            vec![vec![a, b], head(b, a, s), head(a, b, s), end(a), end(b)]
        }
        Shape::Cloud { from, to } => {
            let (a, b) = (on(from), on(to));
            let (l, t, r, d) = (a[0].min(b[0]), a[1].min(b[1]), a[0].max(b[0]), a[1].max(b[1]));
            let corners = [[l, t], [r, t], [r, d], [l, d], [l, t]];
            let mut line = vec![corners[0]];
            for w in corners.windows(2) {
                let (x, y) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
                let n = (x.hypot(y) / (2. * s)).round().clamp(1., 400.);
                for i in 1..=(n * 8.) as usize {
                    let (k, out) = (i as f64 / (n * 8.), ((i % 8) as f64 / 8. * std::f64::consts::PI).sin() * 0.35 / n);
                    line.push([w[0][0] + x * k + y * out, w[0][1] + y * k - x * out]);
                }
            }
            vec![line]
        }
        Shape::Stamp { at } => {
            let (p, wide) = (on(at), (m.text.chars().count().max(m.by.chars().count() + m.date.chars().count().min(10) + 1)) as f64 * s * 0.62 + s);
            vec![frame(p, [p[0] + wide, p[1] + s * 3.2])]
        }
    }
}

/// Where its first line of words begins.
pub fn words_at(m: &Mark, page: P, s: f64) -> P {
    let on = |a: At| [a[0] * page[0], a[1] * page[1]];
    match m.shape {
        Shape::Note { at } => [on(at)[0] + s * 0.7, on(at)[1] + s * 0.35],
        Shape::Arrow { from, .. } => [on(from)[0], on(from)[1] - s * 0.4],
        Shape::Cloud { from, to } => [from[0].min(to[0]) * page[0], from[1].min(to[1]) * page[1] - s],
        Shape::Size { from, to } => [(from[0] + to[0]) / 2. * page[0], (from[1] + to[1]) / 2. * page[1] - s * 0.5],
        Shape::Stamp { at } => [on(at)[0] + s * 0.5, on(at)[1] + s * 1.3],
    }
}

fn safe(t: &str) -> String {
    t.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>().replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The marks of one page as a picture without a ground, to lie over the page. Open ones are red, done ones grey, and
/// one that was put on another version is dashed and orange.
pub fn svg(all: &Marks, page: u32, size: P) -> String {
    let s = (size[0].hypot(size[1]) / 70.).max(1e-6);
    let mut o = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {} {}\" fill=\"none\" stroke-width=\"{:.3}\" font-family=\"sans-serif\" font-size=\"{s:.3}\">\n", size[0], size[1], s / 8.);
    for m in all.marks.iter().filter(|m| m.page == page) {
        let old = all.standing(m) == Standing::OtherVersion;
        let ink = if old { "#c76a00" } else if m.done.is_some() { "#777777" } else { "#c81e1e" };
        o += &format!("<g stroke=\"{ink}\"{}>", if old { format!(" stroke-dasharray=\"{:.3}\"", s / 2.) } else { String::new() });
        for l in strokes(m, size, s) {
            o += "<polyline points=\"";
            o += &l.iter().map(|p| format!("{:.3},{:.3}", p[0], p[1])).collect::<Vec<_>>().join(" ");
            o += "\"/>";
        }
        let [x, y] = words_at(m, size, s);
        o += &format!("<text x=\"{x:.3}\" y=\"{y:.3}\" stroke=\"none\" fill=\"{ink}\">{}</text>", safe(&m.text));
        if matches!(m.shape, Shape::Stamp { .. }) {
            o += &format!("<text x=\"{x:.3}\" y=\"{:.3}\" stroke=\"none\" fill=\"{ink}\">{} {}</text>", y + s * 1.3, safe(&m.by), m.date.get(..10).unwrap_or(&m.date));
        }
        o += "</g>\n";
    }
    o + "</svg>\n"
}
