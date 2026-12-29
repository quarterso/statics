//! Marks from a terminal, to try the crate on a real drawing.
//!
//!   marks DRAWING                                 the list
//!   marks DRAWING csv
//!   marks DRAWING svg PAGE WIDTH HEIGHT           a picture to lie over the page
//!   marks DRAWING note|stamp PAGE X Y WHO TEXT    X and Y from 0 to 1
//!   marks DRAWING arrow|cloud|size PAGE X Y X2 Y2 WHO TEXT
//!   marks DRAWING done ID WHO

use quarter_markup::{csv, now, svg, text, Marks, Shape};

fn work(a: &[String]) -> Result<String, String> {
    let s: Vec<&str> = a.iter().map(String::as_str).collect();
    let [drawing, rest @ ..] = s.as_slice() else { return Err("marks DRAWING [csv | svg | note | arrow | cloud | size | stamp | done]".into()) };
    let mut m = Marks::open(drawing.as_ref()).map_err(|e| e.to_string())?;
    let n = |t: &str| t.parse::<f64>().map_err(|_| format!("{t} is not a number"));
    let (page, shape, who, t) = match *rest {
        [] => return Ok(text(&m)),
        ["csv"] => return Ok(csv(&m)),
        ["svg", page, w, h] => return Ok(svg(&m, n(page)? as u32, [n(w)?, n(h)?])),
        ["done", id, who] => {
            m.done(id, who, &now()).map_err(|e| e.to_string())?;
            m.save().map_err(|e| e.to_string())?;
            return Ok(text(&m));
        }
        ["note", p, x, y, who, t] => (p, Shape::Note { at: [n(x)?, n(y)?] }, who, t),
        ["stamp", p, x, y, who, t] => (p, Shape::Stamp { at: [n(x)?, n(y)?] }, who, t),
        ["arrow", p, x, y, a, b, who, t] => (p, Shape::Arrow { from: [n(x)?, n(y)?], to: [n(a)?, n(b)?] }, who, t),
        ["cloud", p, x, y, a, b, who, t] => (p, Shape::Cloud { from: [n(x)?, n(y)?], to: [n(a)?, n(b)?] }, who, t),
        ["size", p, x, y, a, b, who, t] => (p, Shape::Size { from: [n(x)?, n(y)?], to: [n(a)?, n(b)?] }, who, t),
        _ => return Err("This is not understood. Look at the top of the example.".into()),
    };
    let id = m.add(n(page)? as u32, shape, t, who, &now()).map_err(|e| e.to_string())?;
    m.save().map_err(|e| e.to_string())?;
    Ok(format!("{id}\n"))
}

fn main() {
    match work(&std::env::args().skip(1).collect::<Vec<_>>()) {
        Ok(t) => print!("{t}"),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    }
}
