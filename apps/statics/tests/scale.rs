//! Scale work M3: the memory and time it takes to read a large STEP file for its picture and for its mass. The file is
//! made here: an assembly of boxes and many points that nothing uses. `QUARTER_SCALE_MB` sets its size (8 when it is not
//! set). Run with `--nocapture` to read the numbers. One test only in this file: the counter is of the whole program.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Counted;
static NOW: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn took(n: usize) {
    PEAK.fetch_max(NOW.fetch_add(n, Relaxed) + n, Relaxed);
}

unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        if !p.is_null() {
            took(l.size());
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) };
        NOW.fetch_sub(l.size(), Relaxed);
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, new: usize) -> *mut u8 {
        let q = unsafe { System.realloc(p, l, new) };
        if !q.is_null() {
            if new > l.size() {
                took(new - l.size());
            } else {
                NOW.fetch_sub(l.size() - new, Relaxed);
            }
        }
        q
    }
}

#[global_allocator]
static COUNTED: Counted = Counted;

fn large_step(mb: usize) -> String {
    use quarter_solid::step::boxes::{Group, Piece, Put, boxes};
    let pieces = [Piece { name: "A", size: [100., 50., 20.], density: Some((7.85, "Steel")) }, Piece { name: "B", size: [40., 40., 40.], density: Some((2.7, "Al")) }];
    let text = boxes(&pieces, &[Group { name: "two boxes", puts: vec![Put { piece: 0, at: [0.; 3], z: [0., 0., 1.], x: [1., 0., 0.] }, Put { piece: 1, at: [200., 0., 0.], z: [0., 0., 1.], x: [0., 1., 0.] }] }]);
    let at = text.rfind("ENDSEC").unwrap();
    let mut out = String::with_capacity((mb << 20) + text.len() + 100);
    out.push_str(&text[..at]);
    let mut n = 1_000_000u32;
    while out.len() < mb << 20 {
        out.push_str(&format!("#{n}=CARTESIAN_POINT('',(1.5,2.5,3.5));\n"));
        n += 1;
    }
    out.push_str(&text[at..]);
    out
}

#[test]
fn picture_and_mass_of_a_large_step_file() {
    let mb: usize = std::env::var("QUARTER_SCALE_MB").ok().and_then(|v| v.parse().ok()).unwrap_or(8);
    let text = large_step(mb);
    let bytes = text.as_bytes();
    // As the window did it: the picture and the mass each read the file, at the same time.
    let before = NOW.load(Relaxed);
    PEAK.store(before, Relaxed);
    let from = Instant::now();
    let (model, mass) = std::thread::scope(|s| {
        let picture = s.spawn(|| quarter_solid::read("large.step", bytes));
        let mass = s.spawn(|| statics::mass::roll("large.step", &text, None));
        (picture.join().unwrap(), mass.join().unwrap())
    });
    let peak = PEAK.load(Relaxed) - before;
    println!("statics, read twice: file {} MB, {} ms, peak memory {} MB, {:.2} times the file", text.len() >> 20, from.elapsed().as_millis(), peak >> 20, peak as f64 / text.len() as f64);
    let (model, mass) = (model.unwrap(), mass.unwrap());
    // As the window does it now: one reading for both, with the same answers.
    let before = NOW.load(Relaxed);
    PEAK.store(before, Relaxed);
    let from = Instant::now();
    let (picture, uses) = quarter_solid::read_step(bytes);
    let once = statics::mass::roll_of("large.step", uses.as_ref().map_err(Clone::clone), None).unwrap();
    let one = PEAK.load(Relaxed) - before;
    println!("statics, read once: {} ms, peak memory {} MB, {:.2} times the file", from.elapsed().as_millis(), one >> 20, one as f64 / text.len() as f64);
    let picture = picture.unwrap();
    assert_eq!((&picture.points, &picture.faces, &picture.bodies, picture.missing), (&model.points, &model.faces, &model.bodies, model.missing));
    assert_eq!(once.text(), mass.text());
    assert!(one < peak * 7 / 10, "one reading takes {one} bytes, two took {peak}");
}
