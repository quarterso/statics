//! Sheets that were saved before the words of the trade came in, on 16 December 2026. Each box is known by the id in its
//! brackets. Choices are saved by their words, so each old one has to be read as what it was.

use quarter_report::limits::Answer;
use statics::sheet::{Now, Sheet};
use statics::sums::OLDER;

/// Every choice that a sheet could have, in the order of its box, as the program wrote them until then.
const WROTE: &[(&str, &str, &[&str])] = &[
    ("Beam", "how", &["Held at one end, loaded at the other", "Held at one end, loaded all along", "On two supports, loaded in the middle", "On two supports, loaded all along", "Held fast at both ends, loaded in the middle"]),
    ("Beam", "section", &["Flat bar", "Round bar", "Tube", "Box", "I beam", "Another one, by its numbers"]),
    ("Beam", "weight", &["Leave room for it", "No room: it is in the load, or the bar stands upright"]),
    ("Beam", "change", &["Nobody said whether it changes", "Steady", "Comes and goes"]),
    ("Bolted joint", "thread", &["M1.6", "M2", "M2.5", "M3", "M4", "M5", "M6", "M8", "M10", "M12", "M16", "M20", "M24", "Another one, typed"]),
    ("Bolted joint", "class", &["8.8", "10.9", "12.9", "4.6", "A2-70", "A4-80", "Another one, typed"]),
    ("Bolted joint", "change", &["Nobody said whether it changes", "Steady", "Comes and goes"]),
    ("Shaft", "change", &["Nobody said whether it changes", "Steady", "Comes and goes, between nothing and all of it", "Turns about, all of it both ways"]),
    ("Shaft", "surface", &["Nobody said", "Ground", "Machined or cold-drawn", "Hot-rolled", "As it was forged"]),
    ("Column", "ends", &["Both can turn", "One held fast, the other free", "One held fast, the other can turn", "Both held fast"]),
    ("Column", "section", &["Flat bar", "Round bar", "Tube", "Box", "I beam", "Another one, by its numbers"]),
    ("Tube under pressure", "ends", &["Closed", "Open"]),
    ("Round plate under pressure", "edge", &["Held fast", "Resting"]),
    ("Ball or roller bearing", "type", &["Ball", "Roller"]),
];

/// Every other key that a sheet could have.
const KEYS: &[(&str, &str)] = &[
    ("Beam", "l f b h d t w sa si sw sc|yield bend stress|notch held web"),
    ("Bolted joint", "own_d own_a own_proof n torque pull push k mu share scatter|proof open slip use|cycles thread head"),
    ("Shaft", "d inner torque over bend turns l su kf kfs|yield fatigue whirl twist|fatigue bend"),
    ("Column", "l f b h d t w sa si sw sc|buckle|beside ends twist"),
    ("Tube under pressure", "d t p|yield wider|ports cycles outside"),
    ("Round plate under pressure", "d t p|yield bulge|edge holes"),
    ("Ball or roller bearing", "c c0 p turns|life|static axial grease"),
];

fn file(kind: &str, line: &str) -> Vec<u8> {
    format!("Statics check sheet 1\n\ntitle = Old\n\n[{kind}]\nname = One\nfrom = Test\n{line}\n\nend of the sheet\n").into_bytes()
}

#[test]
fn every_choice_of_an_older_sheet_is_read_as_what_it_was() {
    let mut seen = std::collections::HashSet::new();
    for (kind, id, all) in WROTE {
        for (n, words) in all.iter().enumerate() {
            let s = Sheet::read(&file(kind, &format!("An old label [{id}] = {words}"))).unwrap_or_else(|e| panic!("{kind} {id}: {e}"));
            assert_eq!(s.checks[0].value(id), n.to_string(), "{kind} {id} {words}");
            // Saved again it has the new words, and they are the same choice.
            assert_eq!(Sheet::read(s.to_text().as_bytes()).unwrap().checks[0].value(id), n.to_string());
            seen.insert(*words);
        }
    }
    for (old, _) in OLDER {
        assert!(seen.contains(old), "\"{old}\" was never written");
    }
    assert!(Sheet::read(&file("Beam", "How [how] = Pinned-pinned")).is_err(), "a word of another box is refused");
}

#[test]
fn every_box_of_an_older_sheet_is_still_known() {
    for (kind, keys) in KEYS {
        let [boxes, limits, points] = keys.split('|').collect::<Vec<_>>()[..] else { panic!() };
        let all = boxes.split(' ').map(|k| format!("[{k}]")).chain(limits.split(' ').map(|k| format!("[limit {k}]"))).chain(points.split(' ').flat_map(|k| [format!("[seen {k}]"), format!("[na {k}]")]));
        for key in all {
            Sheet::read(&file(kind, &format!("An old label {key} = 1"))).unwrap_or_else(|e| panic!("{kind} {key}: {e}"));
        }
    }
}

/// The sample as it was saved by three versions: with the first words, with the points, and as it is now.
#[test]
fn the_sample_of_older_versions_comes_to_the_same() {
    let now = Sheet::read(statics::sample::SHEET.as_bytes()).unwrap();
    for old in [include_bytes!("files/arm-first.check").as_slice(), include_bytes!("files/arm-old-words.check")] {
        let s = Sheet::read(old).unwrap();
        for n in 0..2 {
            let (a, b) = (s.judge(n), now.judge(n));
            assert_eq!(a.outs.iter().map(|o| (o.id, o.value)).collect::<Vec<_>>(), b.outs.iter().map(|o| (o.id, o.value)).collect::<Vec<_>>());
            assert_eq!(a.notes.doubts, b.notes.doubts);
        }
        let r = s.report(&Now::None, None);
        assert_eq!((r.exit_code(), r.count(|a| *a == Answer::Crossed), r.count(|a| *a == Answer::Held)), (3, 1, 4));
    }
}

/// A listed steel is known by its values and its source. The words of that source changed too, and a 40 mm bar of the
/// entry for 16 mm was refused before.
#[test]
fn an_older_sheet_keeps_the_thickness_of_its_steel() {
    let text = String::from_utf8(include_bytes!("files/arm-first.check").to_vec()).unwrap().replace("= Box", "= Flat bar").replace("Width [b] = 30 mm", "Width [b] = 40 mm");
    let j = Sheet::read(text.as_bytes()).unwrap().judge(0);
    assert!(j.refused.as_deref().is_some_and(|w| w.contains("40 mm thick") && w.contains("over 16 to 40 mm")), "{:?} {:?}", j.refused, j.verdicts);
}
