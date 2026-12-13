fn cli() -> clap::Command {
    clap::Command::new("tool").subcommand_required(true)
}

fn main() {
    let matches = cli().get_matches();
    let again = cli().try_get_matches();
    let line = cli()
        .get_matches_from(["tool", "ls"]);
}

fn library(args: &[String]) -> Result<clap::ArgMatches, clap::Error> {
    cli().try_get_matches_from(args)
}
