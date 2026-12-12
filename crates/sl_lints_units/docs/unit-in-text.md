## Why

A unit written into a format string tells the reader what the number is, but nothing checks it. When the value behind `{} ms` changes to seconds, the text still says `ms`. A typed value writes its own unit, so the text and the number cannot disagree. Text read back by hand has the same gap in the other direction: a parser that cuts `"ms"` off and parses the rest returns a plain number, and every caller must remember the scale.

The lint reads source files, not tests, benches or examples. It reports two shapes:

1. A placeholder of a format string with a unit after it, in any macro: `format!`, `write!`, `println!`, the `log` and `defmt` macros. The unit may follow after one space (`{} ms`) or without one (`{}ms`, `{}°C`).
2. A function that parses a number and also matches unit text: `strip_suffix("ms")`, `trim_end_matches`, `ends_with`, `split_once`, an `==` or a `match` arm on a unit. One finding per function.

```rust
write!(f, "took {} ms, {:.1} KiB", self.elapsed_ms, kib);   // reported twice
let n: u64 = s.strip_suffix("ms")?.trim().parse().ok()?;    // reported once for the function
```

The lint has no type information. A value that is typed already prints its own unit, so a unit after its placeholder would print twice: such text is rare, and the message states this assumption.

Two spellings are off by default, because most of their findings are not quantities:

| Parameter | Reports | Why off |
|---|---|---|
| `percent` | `{}%` and `{} %` | Progress and shares printed for people |
| `glued-letters` | a one-letter unit without a space: `{}s`, `{}h` | `{}s` is often a plural ending |

A one-letter unit after a space (`{} s`) is always reported.

## How to fix

Print a typed value. An [exact_units](https://exact.vhrd.tech) `Fixed` writes its unit with `{}` (`1500 µs`) and in the unit itself with `{:#}` (`0.0015 s`). For time, `core::time::Duration` needs no dependency and writes its unit with `{:?}` (`1.5ms`).

Read text into a typed value in one place: `exact_units::Exact<U>` implements `FromStr` for a number with its unit and a metric prefix (`1.5 ms`, `24 MHz`), and converts into a `Fixed`. A serde field that holds text with its unit takes `exact_units::serde::with_unit`.

A format that a file or a protocol fixes, such as a header with `ms` after a number, is right as it is: waive the finding with that reason.
