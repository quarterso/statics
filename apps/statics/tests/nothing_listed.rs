//! A table that is whole and lists nothing has checked nothing: it is never a pass.

mod common;
use common::TempDir;
use std::process::Command;

fn run(t: &TempDir, args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_statics")).args(args).current_dir(&t.0).output().expect("statics runs");
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    println!("$ statics {}\n{text}", args.join(" "));
    (out.status.code().unwrap_or(-1), text)
}

fn refused(t: &TempDir, args: &[&str], word: &str, wrong: &mut Vec<String>) {
    let (code, text) = run(t, args);
    if code != 2 || !text.contains(word) {
        wrong.push(format!("{}: exit {code}, {text}", args[0]));
    }
}

#[test]
fn a_table_with_a_heading_and_no_row_is_refused() {
    let t = TempDir::new("nothing-listed");
    let mut wrong = vec![];
    t.write("gap.csv", "name,solver (MPa),hand (MPa)\nend of the table\n");
    refused(&t, &["gap", "gap.csv", "--tolerance", "5 percent"], "no row", &mut wrong);

    let separate = ["separate", "modes.csv", "--excitation", "ex.csv", "--separation", "15 percent", "--complete-to", "2000 Hz"];
    let (modes, ex) = ("part,mode,frequency (Hz)\nbracket,1,900\nend of the modes\n", "name,from,to,orders\nfan,10 Hz,20 Hz,1\nend of the excitation\n");
    t.write("modes.csv", modes);
    t.write("ex.csv", ex);
    assert_eq!(run(&t, &separate).0, 0);
    t.write("modes.csv", "part,mode,frequency (Hz)\nend of the modes\n");
    refused(&t, &separate, "no mode", &mut wrong);
    t.write("modes.csv", modes);
    t.write("ex.csv", "name,from,to,orders\nend of the excitation\n");
    refused(&t, &separate, "no excitation", &mut wrong);

    t.write("req.csv", "id,requirement,type,limit,value,source,file,pointer,unit\nend of the requirements\n");
    refused(&t, &["requirements", "req.csv"], "no requirement", &mut wrong);

    std::fs::create_dir(t.0.join("reports")).unwrap();
    t.write("paragraphs.csv", "paragraph,issue,allowed means\nend of the requirements\n");
    t.write("matrix.csv", "paragraph,means,report,report date,status\nend of the matrix\n");
    refused(&t, &["comply", "matrix.csv", "--requirements", "paragraphs.csv", "--reports", "reports"], "no paragraph", &mut wrong);

    t.write("scope.csv", "item,qty\nend of the scope\n");
    t.write("acme.csv", "item,min qty,unit price (EUR),tooling,lead time\nbracket,1,2,0,10\nend of the quote\n");
    refused(&t, &["quotes", "scope.csv", "acme.csv", "--quantities", "10", "--currency", "EUR"], "no item", &mut wrong);

    t.write("sinks.csv", "name,resistance,airflow\nend of the sinks\n");
    refused(&t, &["heatsink", "sinks.csv", "--power", "10 W", "--ambient", "25 C", "--limit", "60 C", "--other", "1 K/W", "--airflow", "2 m/s"], "no row", &mut wrong);

    t.write("envelope.csv", "weight (kg),cg (mm)\n500,100\n900,100\n900,300\n500,300\nend of the envelope\n");
    t.write("cases.csv", "case,weight (kg),cg (mm)\nend of the cases\n");
    refused(&t, &["cg", "cases.csv", "--envelope", "envelope.csv"], "no case", &mut wrong);
    assert!(wrong.is_empty(), "{wrong:#?}");
}
