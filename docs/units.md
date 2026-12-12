# Units in types

A number that holds a quantity carries its unit in its type, and its name never repeats the unit. The compiler then checks every use of the value, where a name such as `timeout_ms` is checked by no one. This page explains how to choose the type for a value, and what each choice costs a crate.

[exact-units-quantity](lints/C0033.md) (C0033) finds the plain numbers that hold a quantity. Every size tier denies a time held in a plain number and only warns about other quantities, such as sizes, voltages, and ratios. Time comes first because the core library already has a type for it, so a fix needs no new dependency.

## The rule

A quantity, a count, or an index has a type that says what it holds. The name says what the value is for, and the type says what it is measured in.

```rust
pub struct Before { pub timeout_ms: u32 }           // denied: the unit is only in the name
pub struct Repeated { pub timeout_ms: Millis<u32> } // reported: the name repeats the unit
pub struct Typed { pub timeout: Millis<u32> }       // passes
pub struct Spans { pub retry_delay: Duration }      // passes
```

A name that a file or a message format fixes stays on the wire, not on the Rust field. A field of a type that derives `Serialize` or `Deserialize` keeps the old name with `#[serde(rename = "timeout_ms")]`.

## Choosing the type for a time

Four kinds of type hold a time. The table compares them; the sections below say when each one fits.

| Type | Holds | Size | Dependency | Written by serde as |
|---|---|---|---|---|
| `core::time::Duration` | A span, in nanoseconds | 16 bytes (12 on some targets) | None | A struct of seconds and nanoseconds |
| `Fixed<Second, Milli, u32>` (`Millis<u32>`) | A span, at the scale and storage you pick | The storage's size, 4 bytes here | `exact_units`, feature `time` | The plain number |
| `UnixMillis<u64>`, `DeviceMillis<u64>` | A point in time, counted from the Unix epoch or from boot | The storage's size | `exact_units`, feature `time` | The plain number |
| `Fixed<Second, Milli, u32, Range<0, 5000>>` | A span that stays in a known range | The storage's size | `exact_units`, feature `time` | The plain number, checked on reading |

### A span without a dependency

`core::time::Duration` fixes most findings at once. It needs no dependency, every crate on crates.io can use it, and the standard library takes it in `sleep`, timeouts, and `Instant` arithmetic. A published crate takes `Duration` for time, because it cannot depend on `exact_units`, which is not on crates.io.

`Duration` has two costs. It takes 16 bytes where a `u32` took 4, which matters in firmware and in large tables. Through serde it writes a struct of seconds and nanoseconds, so a file or a message that held a plain number changes its shape.

### A span with its own scale and storage

`Fixed<Second, Milli, u32>`, written `Millis<u32>`, has the same bytes as the `u32` it replaces. Adding it to a value in microseconds converts exactly or does not compile. Through serde it writes the plain number, so files and messages keep their shape. Use it in firmware, in serialized types, and wherever the size of `Duration` matters.

### A point in time

A value such as `now_ms` or `created_at_s` is a point in time, not a span. Its type says where the clock starts: `UnixMillis<u64>` counts from the Unix epoch, and `DeviceMillis<u64>` counts from boot. Subtracting two points gives a span, and adding two points does not compile. C0033 suggests these types for a time whose name holds a word such as `now`, `at`, or `expires`.

### A span in a known range

When the code checks a range, such as a timeout of at most 5 seconds, the range belongs in the type: `Fixed<Second, Milli, u32, Range<0, 5000>>`. The type then refuses a value out of range where it is made, and the range is part of the API. [exact-units-bounds](lints/C0035.md) (C0035) suggests the bounds from the crate's own checks and doc comments.

## What a dependency on exact_units costs

A crate that already depends on `exact_units` pays nothing more. For a crate without it, the build time of a minimal crate grows as follows, measured on a 14-core build machine under load, so the times are upper estimates.

| Way | Crates added | Clean debug build | Clean release build |
|---|---|---|---|
| `core::time::Duration` | 0 | +0 s | +0 s |
| `exact_units`, feature `time` | 1 | +4.9 s | +7.1 s |
| Features `time` and `q` | 2 | +7.4 s | +9.6 s |
| Features `time` and `serde` | 8 | +10.8 s | +12.0 s |

A crate that already depends on serde pays less for the last row. The feature `q` adds the `q!` literal, which names its unit (`q!(100 ms)`).

## Levels in the tiers

The size tiers set C0033 to `deny` and list the time units and words in its parameter `core`. A finding on any other word, such as `flash_kib` or `vbat_mv`, is reported at `warn`. To deny every quantity, set the parameter in `spirit_level.toml`:

```toml
[lints.exact-units-quantity]
core = ["*"]
reason = "every quantity is typed in this repo"
```

A repository with many old findings records them in [the baseline](baseline.md): the known ones report at `warn`, and only a new plain time fails the run.
