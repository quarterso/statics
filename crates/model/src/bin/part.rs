//! `statics-part`: makes parts without a window. All of it is `quarter_model::part_cli`, which Statics runs too.

fn main() -> std::process::ExitCode {
    std::process::ExitCode::from(quarter_model::part_cli::run(std::env::args().skip(1).collect()))
}
