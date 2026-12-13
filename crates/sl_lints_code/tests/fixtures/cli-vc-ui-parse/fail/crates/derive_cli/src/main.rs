use clap::Parser;

#[derive(Parser)]
struct Cli {
    #[command(flatten)]
    color: vc_ui::ColorFlag,
}

fn main() {
    let cli = Cli::parse();
    cli.color.apply();
}

fn reload() -> Result<Cli, clap::Error> {
    Cli::try_parse()
}

fn embedded(args: Vec<String>) -> Cli {
    <Cli as Parser>::parse_from(args)
}

/// For any CLI
fn cli_args<A: clap::Parser>() -> A {
    A::parse()
}
