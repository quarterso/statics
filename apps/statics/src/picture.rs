//! Rows 17 and 19: pictures of a part or an assembly for a review, also turning, with parts hidden, cut open or taken apart:
//! `statics picture MODEL --to OUT.png [--view iso|front|back|left|right|top|bottom | --turn DEG --tilt DEG] [--size "1200 800"] [--high "100 mm"] [--hide "A + B"] [--only "C"]
//! [--section "x 10 mm"] [--explode 1.5] [--spin 24] [--edges no] [--json]`.
//!
//! STEP, STL, OBJ or 3MF. `--high` is how many mm the picture is high, so that two pictures have one scale. `--section "x 10 mm"` takes away all that is over x = 10 mm ("-x" what is under it).
//! `--explode 1.5` moves each body away from the middle of all, to one and a half times its distance. `--spin 24` writes 24 pictures of one turn as a moving PNG, which a browser plays.

use std::io::Write;
use std::path::Path;
use std::sync::Arc;

use quarter_solid::{draw, Camera, Cut, Layer, Model, Scene, Shape};
use quarter_units::{number, Kind};

use crate::job::Job;
use crate::shop::{pass, write_new};
use crate::verdict::{bad, parse_args, plain_number, quantity, Check};

const USAGE: &str = "usage: statics picture MODEL --to OUT.png [--view iso|front|back|left|right|top|bottom | --turn DEG --tilt DEG] [--size \"1200 800\"] [--high \"100 mm\"] [--hide \"A + B\"] [--only \"C\"] [--section \"x 10 mm\"] [--explode 1.5] [--spin 24] [--edges no] [--json]";
const INKS: [[u8; 3]; 6] = [[122, 162, 200], [214, 158, 98], [140, 186, 130], [196, 128, 128], [160, 146, 196], [150, 180, 180]];

fn chunk(out: &mut Vec<u8>, name: &[u8; 4], data: &[u8]) {
    out.extend((data.len() as u32).to_be_bytes());
    let mut crc = flate2::Crc::new();
    crc.update(name);
    crc.update(data);
    out.extend(name);
    out.extend(data);
    out.extend(crc.sum().to_be_bytes());
}

/// One picture, or several that follow each other, `wait` hundredths of a second each. The pixels are blue, green, red and one more.
pub(crate) fn png(w: usize, h: usize, frames: &[Vec<u8>], wait: u16) -> Result<Vec<u8>, String> {
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut head = vec![];
    head.extend((w as u32).to_be_bytes());
    head.extend((h as u32).to_be_bytes());
    // Eight bits, red green blue, and the usual packing.
    head.extend([8, 2, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &head);
    let moving = frames.len() > 1;
    if moving {
        let mut a = (frames.len() as u32).to_be_bytes().to_vec();
        a.extend(0u32.to_be_bytes());
        chunk(&mut out, b"acTL", &a);
    }
    let mut seq = 0u32;
    for (n, f) in frames.iter().enumerate() {
        let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default());
        for row in f.chunks(w * 4) {
            let line: Vec<u8> = std::iter::once(0).chain(row.chunks(4).flat_map(|p| [p[2], p[1], p[0]])).collect();
            z.write_all(&line).map_err(|e| e.to_string())?;
        }
        let data = z.finish().map_err(|e| e.to_string())?;
        if moving {
            let mut c = seq.to_be_bytes().to_vec();
            c.extend((w as u32).to_be_bytes());
            c.extend((h as u32).to_be_bytes());
            c.extend([0; 8]);
            c.extend(wait.to_be_bytes());
            c.extend(100u16.to_be_bytes());
            c.extend([0, 0]);
            chunk(&mut out, b"fcTL", &c);
            seq += 1;
        }
        if n == 0 {
            chunk(&mut out, b"IDAT", &data);
        } else {
            let mut d = seq.to_be_bytes().to_vec();
            d.extend(data);
            chunk(&mut out, b"fdAT", &d);
            seq += 1;
        }
    }
    chunk(&mut out, b"IEND", &[]);
    Ok(out)
}

fn names(s: Option<&str>) -> Vec<String> {
    s.map(|s| s.split(" + ").map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).collect()).unwrap_or_default()
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    let done = || -> Result<_, String> {
        let a = parse_args(argv, USAGE, &["--to", "--view", "--turn", "--tilt", "--size", "--high", "--hide", "--only", "--section", "--explode", "--spin", "--edges"])?;
        let to = a.get("--to").filter(|t| t.to_lowercase().ends_with(".png")).ok_or_else(|| format!("--to names a file that ends with .png.\n{USAGE}"))?;
        let bytes = quarter_report::read_file(&a.file, crate::LARGEST_FILE).map_err(|e| format!("{}: {e}", a.file))?;
        let model = quarter_solid::read(&crate::more_a::file_name(&a.file), &bytes).map_err(|e| format!("{}: {e}", a.file))?;
        let missing = model.missing;
        let (hide, only) = (names(a.get("--hide")), names(a.get("--only")));
        for n in hide.iter().chain(&only) {
            if !model.bodies.iter().any(|b| b.name == *n) {
                return Err(format!("no body is named \"{n}\". There are: {}.", model.bodies.iter().map(|b| b.name.as_str()).collect::<std::collections::BTreeSet<_>>().into_iter().collect::<Vec<_>>().join(", ")));
            }
        }
        // Each body is a layer of its own, so that it can be moved.
        let mut bodies: Vec<(String, Arc<Shape>)> = vec![];
        for (n, b) in model.bodies.iter().enumerate() {
            if hide.contains(&b.name) || !only.is_empty() && !only.contains(&b.name) {
                continue;
            }
            let mut m = Model { size: model.size, ..Model::default() };
            let points: Vec<[f32; 3]> = b.faces.clone().flat_map(|f| model.corners(f)).collect();
            let faces: Vec<[u32; 3]> = (0..b.faces.len() as u32).map(|i| [3 * i, 3 * i + 1, 3 * i + 2]).collect();
            let ink = b.colour.or_else(|| (model.bodies.len() > 1).then(|| INKS[n % INKS.len()]));
            m.push(b.name.clone(), ink, &points, &faces);
            bodies.push((b.name.clone(), Arc::new(Shape::new(m))));
        }
        if bodies.is_empty() {
            return Err("every body is hidden, so there is nothing to draw.".into());
        }
        let explode = a.number("--explode")?.unwrap_or(1.);
        if !(1. ..=20.).contains(&explode) {
            return Err("--explode is from 1 to 20.".into());
        }
        let bounds = |all: &[Layer]| all.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |m, l| {
            let mut m = m;
            for k in 0..3 {
                m.0[k] = m.0[k].min(l.shape.low[k] + l.shift[k]);
                m.1[k] = m.1[k].max(l.shape.high[k] + l.shift[k]);
            }
            m
        });
        let mut layers: Vec<Layer> = bodies.iter().map(|b| Layer::of(b.1.clone())).collect();
        let (lo, hi) = bounds(&layers);
        for l in &mut layers {
            l.shift = [0, 1, 2].map(|k| ((l.shape.low[k] + l.shape.high[k]) / 2. - (lo[k] + hi[k]) / 2.) * (explode as f32 - 1.));
        }
        let (lo, hi) = bounds(&layers);
        let mut camera = Camera::around(lo, hi);
        match (a.get("--view"), a.number("--turn")?, a.number("--tilt")?) {
            (None | Some("iso"), None, None) => {}
            (Some(v), None, None) => (camera.turn, camera.tilt) = match v {
                "front" => (0., 0.),
                "right" => (90., 0.),
                "back" => (180., 0.),
                "left" => (-90., 0.),
                "top" => (0., 90.),
                "bottom" => (0., -90.),
                _ => return Err(format!("the view \"{v}\" is not known.\n{USAGE}")),
            },
            (None, turn, tilt) => {
                camera.turn = turn.map_or(camera.turn, |t| t as f32);
                camera.tilt = tilt.map_or(camera.tilt, |t| t.clamp(-90., 90.) as f32);
            }
            _ => return Err("--view, or --turn and --tilt, not both.".into()),
        }
        let size: Vec<f64> = a.get("--size").unwrap_or("1200 800").split_whitespace().map(|n| plain_number("--size", n)).collect::<Result<_, _>>()?;
        let [w, h] = size[..] else { return Err("--size is two numbers of pixels, as in \"1200 800\".".into()) };
        if [w, h].iter().any(|v| v.fract() != 0. || !(16. ..=4000.).contains(v)) {
            return Err("each side of the picture is a whole number from 16 to 4000.".into());
        }
        let (w, h) = (w as usize, h as usize);
        if let Some(v) = a.get("--high") {
            let v = quantity("--high", v, Kind::LENGTH)? * 1e3;
            if v <= 0. {
                return Err("--high has to be more than 0.".into());
            }
            camera.high = v as f32;
        } else if h > w {
            camera.high *= h as f32 / w as f32;
        }
        let cut = a.get("--section").map(|s| -> Result<Cut, String> {
            let (axis, at) = s.trim().split_once(' ').ok_or("--section is an axis and a place, as in \"x 10 mm\".")?;
            let at = quantity("--section", at, Kind::LENGTH)? * 1e3;
            let (sign, axis) = axis.strip_prefix('-').map_or((1., axis), |r| (-1., r));
            let k = ["x", "y", "z"].iter().position(|x| *x == axis).ok_or("the axis of --section is x, y or z.")?;
            let mut out = [0f32; 3];
            out[k] = sign;
            Ok(Cut { out, at: at as f32 * sign })
        }).transpose()?;
        let edges = match a.get("--edges") { None | Some("yes") => true, Some("no") => false, _ => return Err("--edges is yes or no.".into()) };
        let spin = a.number("--spin")?.unwrap_or(1.);
        if spin.fract() != 0. || !(1. ..=120.).contains(&spin) {
            return Err("--spin is a whole number of pictures, up to 120.".into());
        }
        // All pictures of a turn are held at once, four bytes for each point.
        if (w * h) as f64 * spin > 2e8 {
            return Err("so many pictures of this size take more memory than is given here. Make them smaller, or fewer.".into());
        }
        let scene = Scene { layers: &layers, inks: &[], plain: INKS[0], back: [255; 3], edge: [30, 34, 40], open: [226, 120, 60], picked: &[], cut, edges, haze: 0., ground: None };
        let frames: Vec<Vec<u8>> = (0..spin as usize).map(|n| {
            let c = Camera { turn: camera.turn + 360. * n as f32 / spin as f32, ..camera };
            draw(&scene, &c, w, h, 2).pixels
        }).collect();
        write_new(Path::new(to), &png(w, h, &frames, (400. / spin).round().max(2.) as u16)?)?;
        let mut j = Job::new(format!("Picture of {}", crate::more_a::file_name(&a.file)));
        bodies.iter().for_each(|b| j.lines.push(format!("[drawn] {}", b.0)));
        j.value("pictures", spin, "");
        j.value("height of the picture", camera.high as f64, "mm");
        let name = "every face is in the picture";
        j.checks.push(if missing > 0 { Check::not_checked(name, format!("{missing} faces of the file could not be read, so the picture is not whole.")) } else { pass(name, format!("written to {to}, {w} x {h}, {} mm high", number(camera.high as f64))) });
        Ok(j.out(a.json))
    };
    done().unwrap_or_else(bad)
}
