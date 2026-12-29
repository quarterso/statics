//! What `statics-part` says of a part that was made, but not as it was meant. Cases of a designer who drew five parts.

use std::process::Command;

/// The answer as text and as data, and how it ended.
fn made(name: &str, text: &str) -> (String, String, i32) {
    let f = std::env::temp_dir().join(format!("statics-made-{}-{name}.part", std::process::id()));
    std::fs::write(&f, text).unwrap();
    let run = |more: &[&str]| { let o = Command::new(env!("CARGO_BIN_EXE_statics-part")).arg(&f).args(more).output().unwrap(); (String::from_utf8(o.stdout).unwrap(), o.status.code().unwrap()) };
    let ((t, code), (j, _)) = (run(&[]), run(&["--json"]));
    std::fs::remove_file(&f).unwrap();
    (t, j, code)
}

const PLATE: &str = "name = \"P\"\n[[step]]\nname = \"Plate\"\ndo = \"pull\"\nby = \"5 mm\"\nsketch = '''\npoint a 60 0\npoint b 60 40\npoint c 0 40\nline front origin a\nline right a b\nline rear b c\nline left c origin\nlevel front\nupright right\nlevel rear\nupright left\ndistance front = 60 mm\ndistance right = 40 mm\npoint m 45 20\ncircle hole m 4\nradius hole = 4 mm\ndistance m left = 45 mm\ndistance m front = 20 mm\n'''\n";

#[test]
fn a_hole_that_ends_up_outside_is_told_to_be_solid() {
    let (t, j, code) = made("whole", PLATE);
    assert!(t.starts_with("P: made\n") && j.contains("\"pieces\":1") && j.contains("\"notes\":[]"), "{t}{j}");
    assert_eq!(code, 0);
    // The plate gets shorter than where its hole is.
    let (t, j, code) = made("pin", &PLATE.replace("front = 60 mm", "front = 40 mm"));
    assert!(t.starts_with("P: made, in 2 separate pieces, with "), "{t}");
    assert!(t.contains("Plate: hole lies outside the rest of the sketch and is solid, not a hole.\n"), "{t}");
    assert!(j.contains("\"pieces\":2") && j.contains("\"notes\":[{\"step\":\"Plate\",\"note\":\"hole lies outside"), "{j}");
    assert_eq!(code, 0);
}

#[test]
fn loose_pieces_are_counted_and_the_step_is_named() {
    let more = |s: &str| format!("{PLATE}[[step]]\nname = \"Peg\"\ndo = \"pull\"\nby = \"8 mm\"\nshape = [{{ circle = \"6 mm\", at = [\"{s}\", \"10 mm\"] }}]\n");
    let (t, j, _) = made("on", &more("10 mm"));
    assert!(t.starts_with("P: made\n") && j.contains("\"pieces\":1"), "{t}{j}");
    let (t, j, _) = made("off", &more("80 mm"));
    assert!(t.starts_with("P: made, in 2 separate pieces, with ") && t.contains("Peg: The part is in 2 separate pieces since this step.\n"), "{t}");
    assert!(j.contains("\"pieces\":2"), "{j}");
    // A later step that joins them again takes the note away.
    let bridge = "[[step]]\nname = \"Bridge\"\ndo = \"pull\"\nby = \"2 mm\"\nshape = [{ rect = [\"60 mm\", \"4 mm\"], at = [\"60 mm\", \"10 mm\"] }]\n";
    let (t, j, _) = made("joined", &format!("{}{bridge}", more("80 mm")));
    assert!(t.starts_with("P: made\n") && j.contains("\"pieces\":1") && j.contains("\"notes\":[]"), "{t}{j}");
    // A closed box has a room inside, and is one piece.
    let (_, j, _) = made("box", "name = \"B\"\n[[step]]\nname = \"B\"\ndo = \"pull\"\nby = \"20 mm\"\nshape = [{ rect = [\"30 mm\", \"30 mm\"] }]\n[[step]]\nname = \"In\"\ndo = \"hollow\"\nwall = \"2 mm\"\nopen = []\n");
    assert!(j.contains("\"pieces\":1") && j.contains("\"volume_mm3\":7183.99"), "{j}");
}

#[test]
fn where_each_hole_is_and_how_each_drawing_lies() {
    // On the rear side x runs to the left of the part, as somebody sees it who stands behind it.
    let text = format!("{PLATE}[[step]]\nname = \"Eye\"\ndo = \"cut\"\non = \"Plate.rear\"\nby = \"6 mm\"\nsketch = \"\"\"\npoint p 20 0\ncircle eye p 1.5\n\"\"\"\n[[step]]\nname = \"Lid\"\ndo = \"pull\"\non = \"Plate.top\"\nby = \"2 mm\"\nsketch = \"\"\"\npoint p 10 10\ncircle lid p 3\n\"\"\"\n[[step]]\nname = \"Foot\"\ndo = \"pull\"\non = \"Plate.bottom\"\nby = \"2 mm\"\nsketch = \"\"\"\npoint p -10 10\ncircle foot p 3\n\"\"\"\n");
    let (t, j, _) = made("places", &text);
    assert!(j.contains("{\"diameter_mm\":8,\"depth_mm\":5,\"at_mm\":[45,20,2.5],\"axis\":[0,0,1]}"), "{j}");
    assert!(j.contains("{\"diameter_mm\":3,\"depth_mm\":6,\"at_mm\":[10,37,2.5],\"axis\":[0,1,0]}"), "{j}");
    assert!(j.contains("{\"step\":\"Eye\",\"on\":\"Plate.rear\",\"origin_mm\":[30,40,2.5],\"x_direction\":[-1,0,0],\"y_direction\":[0,0,1]}"), "{j}");
    assert!(j.contains("{\"step\":\"Lid\",\"on\":\"Plate.top\",\"origin_mm\":[0,0,5],\"x_direction\":[1,0,0],\"y_direction\":[0,1,0]}"), "{j}");
    assert!(j.contains("{\"step\":\"Foot\",\"on\":\"Plate.bottom\",\"origin_mm\":[0,0,0],\"x_direction\":[-1,0,0],\"y_direction\":[0,1,0]}"), "{j}");
    assert!(t.contains("  holes      1 of 8 mm, 5 mm deep, at 45, 20, 2.5\n"), "{t}");
    assert!(t.contains("  Eye        on Plate.rear: its 0, 0 is at 30, 40, 2.5, its x runs along -x, its y along z\n"), "{t}");
}

#[test]
fn the_part_in_the_guide_is_made_as_it_stands_there() {
    let guide = include_str!("../../../docs/guide/statics.md").replace("\r\n", "\n");
    let all: Vec<&str> = guide.split("```toml\n").skip(1).filter_map(|t| t.split("```").next()).filter(|t| t.starts_with("name = ")).collect();
    let [text] = all[..] else { panic!("{} parts in the guide", all.len()) };
    let (t, j, code) = made("guide", text);
    assert!(code == 0 && t.starts_with("Mount: made\n") && j.contains("\"notes\":[]"), "{t}{j}");
    assert!(t.contains("1 of 22 mm") && t.contains("4 of 4.5 mm"), "{t}");
}
