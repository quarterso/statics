//! Round 6: every file that the new commands read (S-N curve, history, table of blocks, margin table, spectrum, disc, parts list),
//! cut at every byte and opened by the command that a person types. No panic, no hang, and no PASS, no "complete" and no exit 0 on a
//! file that has lost more than blanks at its end. A history is read without its closing line too: it is then Not checked, and never a PASS. A cut that takes only the line end after "end of ..." leaves the file whole.

mod common;

use std::ffi::OsString;
use std::path::Path;
use std::process::Command;

use common::TempDir;

fn cuts(len: usize) -> Vec<usize> {
    if len <= 20_000 { (0..len).collect() } else { (0..400).map(|n| n * len / 400).chain([len - 1, len - 2]).collect() }
}

/// `args` is given the path of the cut file and returns the whole command line after `statics`.
fn every_cut(label: &str, whole: &str, args: &dyn Fn(&Path) -> Vec<OsString>) {
    every_cut_ends(label, whole, &[2], args)
}

/// The same, with the exit codes that a cut file may end with. None of them is a pass.
fn every_cut_ends(label: &str, whole: &str, ends: &[i32], args: &dyn Fn(&Path) -> Vec<OsString>) {
    let d = TempDir::new(&format!("cut6-{label}"));
    let f = d.0.join("cut.txt");
    let run = |bytes: &[u8]| {
        std::fs::write(&f, bytes).unwrap();
        let o = Command::new(env!("CARGO_BIN_EXE_statics")).args(args(&f)).current_dir(&d.0).output().unwrap();
        let text = String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr);
        assert!(!text.contains("panicked"), "{label}: {text}");
        (o.status.code().unwrap_or_else(|| panic!("{label} was ended by a signal")), text)
    };
    let all = whole.as_bytes();
    let (code, text) = run(all);
    assert!([0, 3, 5].contains(&code), "{label}: the whole file gives {code}: {text}");
    for cut in cuts(all.len()) {
        let (c, t) = run(&all[..cut]);
        let still_whole = all[cut..].iter().all(u8::is_ascii_whitespace);
        assert!([0, 2, 3, 5].contains(&c), "{label} cut at {cut}: exit {c}: {t}");
        if !still_whole { assert!(ends.contains(&c) && !t.contains("PASS"), "{label} cut at {cut} of {} is not refused: exit {c}\n{t}", all.len()) }
    }
}

fn os(v: &[&str]) -> Vec<OsString> {
    v.iter().map(OsString::from).collect()
}

#[test]
fn a_cut_s_n_curve_a_cut_history_and_a_cut_table_of_blocks_are_never_judged() {
    let curve = "Statics S-N curve 1\ntitle = hand curve\nunit = MPa\nultimate = 600 MPa\nbasquin: 6000 | -0.5 | 100 | 10000000\nend of the S-N curve\n";
    let points = "Statics S-N curve 1\nunit = MPa\npoint: 1000 | 400\npoint: 100000 | 100\nend of the S-N curve\n";
    let history = "load\n-2\n1\n-3\n5\n-1\n3\n-4\n4\n-2\nend of the history\n";
    let blocks = "amplitude,mean,count\n50,100,1000\n60,0,10\nend of the blocks\n";
    let d = TempDir::new("cut6-life-fixed");
    let (h, c, b) = (d.write("h.csv", history), d.write("c.sn", curve), d.write("b.csv", blocks));
    every_cut("curve-basquin", curve, &|f| { let mut a = os(&["life"]); a.extend([f.as_os_str().to_owned(), h.as_os_str().to_owned()]); a.extend(os(&["--mean", "goodman", "--scatter", "3", "--factor", "10"])); a });
    every_cut("curve-points", points, &|f| { let mut a = os(&["life"]); a.extend([f.as_os_str().to_owned(), h.as_os_str().to_owned()]); a.extend(os(&["--mean", "none", "--scatter", "1", "--factor", "1"])); a });
    every_cut_ends("history", history, &[2, 5], &|f| { let mut a = os(&["life"]); a.extend([c.as_os_str().to_owned(), f.as_os_str().to_owned()]); a.extend(os(&["--mean", "none", "--scatter", "3", "--factor", "10"])); a });
    every_cut("blocks", blocks, &|f| { let mut a = os(&["life"]); a.extend([c.as_os_str().to_owned()]); a.extend(os(&["--table"])); a.push(f.as_os_str().to_owned()); a.extend(os(&["--mean", "swt", "--scatter", "3", "--unit", "MPa"])); a });
}

#[test]
fn a_cut_margin_table_spectrum_disc_and_parts_list_are_never_judged() {
    every_cut("margins", "part,load case,applied,allowable,unit,factor\nbracket,crash,120,200,MPa,1.5\nhinge,crash,10 kN,3000 lbf,,1.25\nrib,side,2.3,2.53,,1.1\nend of the table\n", &|f| { let mut a = os(&["margins"]); a.push(f.as_os_str().to_owned()); a });
    every_cut("spectrum", "frequency,asd\n20,0.04\n2000,0.04\nend of the spectrum\n", &|f| { let mut a = os(&["random"]); a.push(f.as_os_str().to_owned()); a.extend(os(&["--fn", "100", "--q", "10", "--stress-per-g", "2 MPa", "--allowable", "60 MPa"])); a });
    every_cut("disc", "Statics disc 1\ntitle = test disc\nunit = mm\ndensity = 7800 kg/m3\nbore = solid\nspeed = 10000 rpm\noverspeed = 12000 rpm\nstrength = 900 MPa\nutilisation = 0.85\nprofile: 0 | 20\nprofile: 200 | 20\nend of the disc\n", &|f| { let mut a = os(&["disc"]); a.push(f.as_os_str().to_owned()); a });
    every_cut("parts", "part,qty,mass,x,y,z\nA,2,3 kg,100 mm,0 mm,50 mm\nB,1,5 kg,0.3 m,20 mm,0.1 m\nC,4,500 g,10 in,-50 mm,0 mm\nend of the parts\n", &|f| { let mut a = os(&["balance"]); a.push(f.as_os_str().to_owned()); a });
}
