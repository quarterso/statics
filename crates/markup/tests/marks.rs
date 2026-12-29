use std::fs;
use std::path::PathBuf;

use quarter_markup::{beside, csv, paper_length, strokes, svg, text, Error, Marks, Shape, Standing};

const DAY: &str = "2026-12-14";

/// A drawing in a folder of its own. The folder goes when the test ends.
struct Desk(PathBuf);

impl Desk {
    fn new(name: &str, drawing: &[u8]) -> Desk {
        let d = std::env::temp_dir().join(format!("quarter-markup-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("bracket.pdf"), drawing).unwrap();
        Desk(d)
    }
    fn drawing(&self) -> PathBuf {
        self.0.join("bracket.pdf")
    }
    fn file(&self) -> PathBuf {
        beside(&self.drawing())
    }
    fn open(&self) -> Marks {
        Marks::open(&self.drawing()).unwrap()
    }
}

impl Drop for Desk {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn five(m: &mut Marks) -> Vec<String> {
    [
        (1, Shape::Note { at: [0.25, 0.1] }, "Which radius is this?"),
        (1, Shape::Arrow { from: [0.6, 0.2], to: [0.5, 0.3333333333] }, "Break this edge"),
        (2, Shape::Cloud { from: [0.1, 0.1], to: [0.4, 0.3] }, "These two holes moved"),
        (2, Shape::Size { from: [0.1, 0.8], to: [0.5, 0.8] }, "84 ±0.1"),
        (1, Shape::Stamp { at: [0.7, 0.9] }, "APPROVED"),
    ]
    .into_iter()
    .map(|(p, s, t)| m.add(p, s, t, "Ana", DAY).unwrap())
    .collect()
}

#[test]
fn every_kind_is_kept_and_the_drawing_is_never_touched() {
    let d = Desk::new("kept", b"%PDF-1.7 version A");
    let before = (fs::read(d.drawing()).unwrap(), fs::metadata(d.drawing()).unwrap().modified().unwrap());
    let mut m = d.open();
    assert!(m.marks.is_empty() && m.warnings().is_empty() && !d.file().exists());
    let ids = five(&mut m);
    m.done(&ids[0], "Ben", "2026-12-15T08:00:00Z").unwrap();
    m.save().unwrap();
    let again = d.open();
    assert_eq!(again.marks, m.marks);
    assert_eq!(again.marks.iter().map(|m| m.shape.word()).collect::<Vec<_>>(), ["note", "arrow", "cloud", "size", "stamp"]);
    assert_eq!(again.get(&ids[1]).unwrap().shape, Shape::Arrow { from: [0.6, 0.2], to: [0.5, 0.333333] });
    assert!(again.warnings().is_empty() && again.marks.iter().all(|k| again.standing(k) == Standing::Same));
    assert_eq!((fs::read(d.drawing()).unwrap(), fs::metadata(d.drawing()).unwrap().modified().unwrap()), before);
    // One line for what it is, one for each mark, and nothing else in the folder.
    assert_eq!(fs::read_to_string(d.file()).unwrap().lines().count(), 6);
    assert_eq!(fs::read_dir(&d.0).unwrap().count(), 2);
    // Saved twice, it is the same file.
    let (first, mut again) = (fs::read(d.file()).unwrap(), again);
    again.save().unwrap();
    assert_eq!(fs::read(d.file()).unwrap(), first);
}

#[test]
fn another_version_of_the_drawing_is_said_and_nothing_moves_by_itself() {
    let d = Desk::new("version", b"%PDF-1.7 version A");
    let mut m = d.open();
    let ids = five(&mut m);
    m.save().unwrap();
    fs::write(d.drawing(), b"%PDF-1.7 version B").unwrap();
    let mut m = d.open();
    assert!(m.marks.iter().all(|k| m.standing(k) == Standing::OtherVersion));
    assert_eq!(m.warnings(), ["5 of 5 marks were put on another version of bracket.pdf. Their places were not moved: look at each before you trust it."]);
    assert_eq!(m.get(&ids[0]).unwrap().shape, Shape::Note { at: [0.25, 0.1] });
    // Saving, answering and writing do not take a mark over. Only a person who places it does.
    m.done(&ids[1], "Ben", DAY).unwrap();
    m.write(&ids[1], "Done on B").unwrap();
    m.save().unwrap();
    let mut m = d.open();
    assert_eq!(m.marks.iter().filter(|k| m.standing(k) == Standing::OtherVersion).count(), 5);
    m.place(&ids[0], 2, Shape::Note { at: [0.3, 0.1] }).unwrap();
    let new = m.add(1, Shape::Note { at: [0.5, 0.5] }, "New on B", "Ben", DAY).unwrap();
    m.save().unwrap();
    let m = d.open();
    assert_eq!(m.standing(m.get(&ids[0]).unwrap()), Standing::Same);
    assert_eq!(m.standing(m.get(&new).unwrap()), Standing::Same);
    assert!(m.warnings()[0].starts_with("4 of 6 marks"));
    assert_eq!(csv(&m).matches("another version").count(), 4);
    assert_eq!(text(&m).matches("put on another version\n").count(), 4);
    // The first version comes back: its marks are right again, and the two of B are the old ones.
    fs::write(d.drawing(), b"%PDF-1.7 version A").unwrap();
    assert!(d.open().warnings()[0].starts_with("2 of 6 marks"));
}

#[test]
fn a_drawing_that_is_gone_keeps_its_marks_and_takes_no_new_ones() {
    let d = Desk::new("gone", b"A");
    let mut m = d.open();
    five(&mut m);
    m.save().unwrap();
    fs::remove_file(d.drawing()).unwrap();
    let mut m = d.open();
    assert_eq!((m.marks.len(), m.standing(&m.marks[0])), (5, Standing::NoDrawing));
    assert_eq!(m.warnings(), ["bracket.pdf is not there. These are its marks only."]);
    assert!(matches!(m.add(1, Shape::Note { at: [0., 0.] }, "x", "Ana", DAY), Err(Error::NoDrawing(_))));
}

#[test]
fn damaged_lines_are_named_kept_and_written_back() {
    let d = Desk::new("damaged", b"A");
    let mut m = d.open();
    five(&mut m);
    m.save().unwrap();
    let good = fs::read_to_string(d.file()).unwrap();
    let l: Vec<&str> = good.lines().collect();
    let cut = &l[2][..l[2].len() - 30];
    let off = l[3].replace("0.4", "4.0");
    let mut bad = [l[0], l[1], cut, &off, "<<<<<<< theirs", l[1], l[5]].join("\n").into_bytes();
    bad.extend(b"\n\xff\xfe\x00not text\n");
    fs::write(d.file(), &bad).unwrap();
    let mut m = d.open();
    assert_eq!(m.marks.len(), 2);
    assert_eq!(m.damaged.iter().map(|x| x.line).collect::<Vec<_>>(), [3, 4, 5, 6, 8]);
    assert_eq!(m.damaged[0].why, "it stops in the middle");
    assert_eq!(m.damaged[1].why, "its place is not on the page");
    assert!(m.damaged[3].why.starts_with("there is a mark "));
    assert_eq!(m.warnings()[0], "Line 3 of the marks cannot be read: it stops in the middle. It is kept in the file.");
    m.add(1, Shape::Note { at: [0.5, 0.5] }, "After", "Ana", DAY).unwrap();
    m.save().unwrap();
    let after = fs::read(d.file()).unwrap();
    for part in [cut.as_bytes(), off.as_bytes(), b"<<<<<<< theirs", b"\xff\xfe\x00not text"] {
        assert!(after.windows(part.len()).any(|w| w == part));
    }
    let again = d.open();
    assert_eq!((again.marks.len(), again.damaged.len()), (3, 5));
}

#[test]
fn a_file_that_is_cut_anywhere_never_panics_and_loses_only_its_last_mark() {
    let d = Desk::new("cut", b"A");
    let mut m = d.open();
    five(&mut m);
    m.save().unwrap();
    let good = fs::read(d.file()).unwrap();
    let head = good.iter().position(|b| *b == b'\n').unwrap();
    for n in 0..good.len() {
        fs::write(d.file(), &good[..n]).unwrap();
        let whole = good[..n].iter().filter(|b| **b == b'\n').count();
        match Marks::open(&d.drawing()) {
            Ok(m) => assert!(m.marks.len() + 1 >= whole && m.marks.len() <= whole && m.damaged.len() <= 1, "{n}"),
            Err(Error::NotMarks(_)) => assert!(n < head, "{n}"),
            Err(e) => panic!("{n}: {e}"),
        }
    }
}

#[test]
fn something_else_is_not_written_over() {
    let d = Desk::new("else", b"A");
    for other in [&b"dear diary\nit rained\n"[..], b"\x89PNG\r\n\x1a\n\0\0\0", b"{}", b"[1,2]\n{\"a\":1}"] {
        fs::write(d.file(), other).unwrap();
        assert!(matches!(Marks::open(&d.drawing()), Err(Error::NotMarks(_))));
        assert_eq!(fs::read(d.file()).unwrap(), other);
    }
    fs::write(d.file(), "{\"marks\":2,\"drawing\":\"bracket.pdf\"}\n").unwrap();
    assert!(matches!(Marks::open(&d.drawing()), Err(Error::Newer(2))));
    // An empty file has no marks, and is no error.
    fs::write(d.file(), "").unwrap();
    assert!(d.open().marks.is_empty());
}

#[test]
fn two_people_do_not_write_over_each_other() {
    let d = Desk::new("two", b"A");
    let (mut a, mut b) = (d.open(), d.open());
    a.add(1, Shape::Note { at: [0.1, 0.1] }, "From Ana", "Ana", DAY).unwrap();
    b.add(1, Shape::Note { at: [0.2, 0.2] }, "From Ben", "Ben", DAY).unwrap();
    a.save().unwrap();
    assert!(matches!(b.save(), Err(Error::ChangedMeanwhile(_))));
    assert_eq!(d.open().marks[0].text, "From Ana");
    // Ana can go on saving. A drawing that is replaced under her is said before her mark is tied to the wrong one.
    a.add(1, Shape::Note { at: [0.3, 0.3] }, "Second", "Ana", DAY).unwrap();
    a.save().unwrap();
    fs::write(d.drawing(), b"B").unwrap();
    a.add(1, Shape::Note { at: [0.4, 0.4] }, "Third", "Ana", DAY).unwrap();
    assert!(matches!(a.save(), Err(Error::DrawingChangedMeanwhile(_))));
    assert_eq!(d.open().marks.len(), 2);
}

#[test]
fn what_a_newer_program_wrote_is_kept() {
    let d = Desk::new("newer", b"A");
    let mut m = d.open();
    let id = m.add(1, Shape::Note { at: [0.1, 0.1] }, "Hello", "Ana", DAY).unwrap();
    m.save().unwrap();
    let t = fs::read_to_string(d.file()).unwrap().replace("\"marks\":1", "\"marks\":1,\"sheet\":\"A3\"").replace("\"page\":1", "\"page\":1,\"colour\":\"blue\"");
    fs::write(d.file(), t).unwrap();
    let mut m = d.open();
    m.done(&id, "Ben", DAY).unwrap();
    m.save().unwrap();
    let t = fs::read_to_string(d.file()).unwrap();
    assert!(t.contains("\"sheet\":\"A3\"") && t.contains("\"colour\":\"blue\""), "{t}");
    assert_eq!(t.matches("\"kind\"").count(), 1);
}

#[test]
fn marks_that_make_no_sense_are_refused_and_change_nothing() {
    let d = Desk::new("sense", b"A");
    let mut m = d.open();
    let at = |x: f64, y: f64| Shape::Note { at: [x, y] };
    for (page, shape, t, by, date) in [
        (0, at(0.1, 0.1), "x", "Ana", DAY),
        (1, at(1.01, 0.1), "x", "Ana", DAY),
        (1, at(0.1, f64::NAN), "x", "Ana", DAY),
        (1, at(0.1, -0.1), "x", "Ana", DAY),
        (1, at(0.1, 0.1), " ", "Ana", DAY),
        (1, at(0.1, 0.1), "x", "", DAY),
        (1, at(0.1, 0.1), "x", "Ana", "14.12.2026"),
        (1, Shape::Arrow { from: [0.1, 0.1], to: [0.1, 0.1] }, "", "Ana", DAY),
        (1, Shape::Size { from: [0.1, 0.1], to: [0.2, 0.1] }, "", "Ana", DAY),
    ] {
        assert!(matches!(m.add(page, shape, t, by, date), Err(Error::Wrong(_))), "{t}");
    }
    assert!(m.add(1, at(0.1, 0.1), &"x".repeat(4001), "Ana", DAY).is_err());
    let id = m.add(1, at(0.1, 0.1), "x", "Ana", DAY).unwrap();
    let before = m.marks.clone();
    assert!(m.write(&id, "").is_err() && m.done(&id, "Ben", "tomorrow").is_err() && m.place(&id, 0, at(0.2, 0.2)).is_err());
    assert_eq!(m.marks, before);
    assert!(matches!(m.done("nothing", "Ben", DAY), Err(Error::NoSuchMark(_))));
    m.done(&id, "Ben", DAY).unwrap();
    assert!(m.get(&id).unwrap().done.is_some());
    m.reopen(&id).unwrap();
    assert!(m.get(&id).unwrap().done.is_none());
    assert_eq!(m.remove(&id).unwrap().text, "x");
    assert!(m.marks.is_empty());
}

#[test]
fn the_list_as_csv_and_as_text() {
    let d = Desk::new("list", b"A");
    let mut m = d.open();
    let first = m.add(2, Shape::Size { from: [0.1, 0.8], to: [0.5, 0.8] }, "84 \"fit\", see\nsheet 2", "Ana", DAY).unwrap();
    let sum = m.add(1, Shape::Note { at: [0.255, 0.1] }, "=HYPERLINK(\"http://x\",\"y\")", "@Ben", DAY).unwrap();
    let less = m.add(1, Shape::Note { at: [1., 0.] }, "-0.1 mm", "Ana", DAY).unwrap();
    m.add(1, Shape::Note { at: [1., 1.] }, "-1+2|x!A0", "Ana", DAY).unwrap();
    m.done(&first, "Ben", "2026-12-15").unwrap();
    let c = csv(&m);
    let want = format!(
        "id,page,kind,state,text,by,date,done by,done on,left %,top %,to left %,to top %,drawing\n\
         {first},2,size,done,\"84 \"\"fit\"\", see\nsheet 2\",Ana,2026-12-14,Ben,2026-12-15,10.00,80.00,50.00,80.00,this version\n\
         {sum},1,note,open,\"'=HYPERLINK(\"\"http://x\"\",\"\"y\"\")\",'@Ben,2026-12-14,,,25.50,10.00,,,this version\n\
         {less},1,note,open,-0.1 mm,Ana,2026-12-14,,,100.00,0.00,,,this version\n"
    );
    assert!(c.starts_with(&want), "{c}");
    assert!(c.contains(",'-1+2|x!A0,"), "{c}");
    let t = text(&m);
    assert!(t.starts_with("3 open, 1 done\n"), "{t}");
    assert_eq!(t.lines().count(), 5, "{t}");
    // The done one is last, on one line.
    assert!(t.lines().last().unwrap().ends_with("84 \"fit\", see sheet 2  (Ana, 2026-12-14; done by Ben, 2026-12-15)"), "{t}");
}

#[test]
fn a_mark_is_drawn_at_its_part_of_a_page_of_any_size() {
    let d = Desk::new("drawn", b"A");
    let mut m = d.open();
    five(&mut m);
    for page in [[210., 297.], [4967., 3508.], [1., 1.]] {
        let s = page[0] / 100.;
        for k in &m.marks {
            let l = strokes(k, page, s);
            assert!(!l.is_empty() && l.iter().flatten().flatten().all(|v| v.is_finite()));
        }
        let arrow = strokes(&m.marks[1], page, s);
        assert_eq!(arrow[0], [[0.6 * page[0], 0.2 * page[1]], [0.5 * page[0], 0.333333 * page[1]]]);
        assert_eq!(arrow[1][1], arrow[0][1]);
        // A cloud goes around its corners, and never into them.
        let (left, top, right, under) = (0.1 * page[0], 0.1 * page[1], 0.4 * page[0], 0.3 * page[1]);
        let e = page[0] * 1e-9;
        for p in strokes(&m.marks[2], page, s).concat() {
            assert!(p[0] <= left + e || p[0] >= right - e || p[1] <= top + e || p[1] >= under - e, "{p:?}");
        }
    }
    // 0.4 of the width of an A4 sheet is 84 mm.
    assert!((paper_length([0.1, 0.8], [0.5, 0.8], [210., 297.]) - 84.).abs() < 1e-9);
    m.write(&m.marks[0].id.clone(), "<script>&\"").unwrap();
    let p = svg(&m, 1, [210., 297.]);
    assert_eq!((p.matches("<g ").count(), p.matches("</g>").count()), (3, 3));
    assert!(p.contains("&lt;script&gt;&amp;&quot;") && !p.contains("<script"));
    assert_eq!(svg(&m, 7, [210., 297.]).matches("<g ").count(), 0);
}
