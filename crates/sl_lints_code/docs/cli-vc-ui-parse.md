## Why

clap lists the possible values after a wrong value, but not after a missing one: `tool glow` without its argument says only that `<EFFECT>` was not provided, and the reader has to run `--help` to learn what to type. `vc_ui::parse` and `vc_ui::matches` parse as clap does and add the choices to that error, each with its help line: the possible values of a missing argument, the subcommands of a missing subcommand. They also print the error in the colour `--color` asks for. A crate that depends on [vc_ui](https://github.com/vhrdtech/vhrd_cli) and still calls clap's `parse()` or `get_matches()` has the better error at hand and does not show it.

## Example

```rust
let cli = Cli::parse();            // reported
let cli: Cli = vc_ui::parse();     // lists the choices

let matches = cli().get_matches(); // reported
let matches = vc_ui::matches(cli); // `cli` is the function that builds the command
```

```text
error: the following required arguments were not provided:
  <EFFECT>

  tip: possible values for <EFFECT>:
    solid    One colour
    breathe  Fades in and out
```

## How to fix

| clap | vc_ui |
|---|---|
| `Cli::parse()` | `vc_ui::parse::<Cli>()` |
| `Cli::try_parse()` | `vc_ui::try_parse_from::<Cli>(std::env::args_os())` |
| `Cli::parse_from(args)`, `Cli::try_parse_from(args)` | `vc_ui::try_parse_from::<Cli>(args)` |
| `cli().get_matches()` | `vc_ui::matches(cli)` |
| `cli().try_get_matches()` | `vc_ui::try_matches_from(cli, std::env::args_os())` |
| `cli().get_matches_from(args)`, `cli().try_get_matches_from(args)` | `vc_ui::try_matches_from(cli, args)` |

The two `try_` functions return clap's error with the choices added; `unwrap_or_else(|e| e.exit())` prints it and exits as `parse_from` does. `vc_ui::matches` takes the function that builds the command, not the command: it builds it again to find the choices. If `vc_ui` has no `parse`, its locked version is older than the function: `cargo update -p vc_ui`.

The lint looks at the crates with a normal dependency on `vc_ui`. Test code, benches and examples are left out, so a test may call `Cli::try_parse_from`. A `T::parse()` counts when clap's `Parser` trait is in scope in the file or the crate derives `Parser` for `T`, and `T` has no `parse` function of its own.
