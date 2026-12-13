use clap::Parser;

#[derive(Parser)]
struct Cli {
    level: u8,
}

/// Its own `parse`, which wins over a trait's
struct Env;

impl Env {
    fn parse() -> Self {
        Self
    }
}

fn cli() -> clap::Command {
    clap::Command::new("tool")
}

fn main() {
    let cli: Cli = vc_ui::parse();
    let line = vc_ui::try_parse_from::<Cli>(["tool", "3"]);
    let matches = vc_ui::matches(cli);
    let some = vc_ui::try_matches_from(cli, ["tool"]);
    let env = Env::parse();
    let date = Date::parse("2026-11-13");
    let n = "3".parse::<u8>();
    // Cli::parse() in a comment, "cli().get_matches()" in a string
    let text = "Cli::parse()";
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_level() {
        assert_eq!(Cli::try_parse_from(["tool", "3"]).unwrap().level, 3);
        cli().get_matches_from(["tool"]);
    }
}
