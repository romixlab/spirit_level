# Units in types

A number that holds a quantity carries its unit in its type, and its name never repeats the unit. The compiler then checks every use, where a name such as `timeout_ms` is checked by no one. This page explains how to choose the type for a time.

[exact-units-quantity](lints/C0033.md) (C0033) finds plain numbers that hold a quantity. Every size tier denies a time in a plain number and warns about other quantities. Time comes first because the core library has a type for it.

## The rule

The name says what the value is for, and the type says what it is measured in.

```rust
pub struct Before { pub timeout_ms: u32 }           // denied: the unit is only in the name
pub struct Repeated { pub timeout_ms: Millis<u32> } // reported: the name repeats the unit
pub struct Typed { pub timeout: Millis<u32> }       // passes
pub struct Spans { pub retry_delay: Duration }      // passes
```

A name that a file or a message format fixes stays on the wire, not on the Rust field. A field of a type that derives `Serialize` or `Deserialize` keeps the old name with `#[serde(rename = "timeout_ms")]`.

## Choosing the type for a time

Four kinds of type hold a time.

| Type | Holds | Size | Dependency | Written by serde as |
|---|---|---|---|---|
| `core::time::Duration` | A span, in nanoseconds | 16 bytes (12 on some targets) | None | A struct of seconds and nanoseconds |
| `Fixed<Second, Milli, u32>` (`Millis<u32>`) | A span, at the scale and storage you pick | The storage's size, 4 bytes here | `exact_units`, feature `time` | The plain number |
| `UnixMillis<u64>`, `DeviceMillis<u64>` | A point in time, counted from the Unix epoch or from boot | The storage's size | `exact_units`, feature `time` | The plain number |
| `Fixed<Second, Milli, u32, Range<0, 5000>>` | A span that stays in a known range | The storage's size | `exact_units`, feature `time` | The plain number, checked on reading |

### A span without a dependency

`core::time::Duration` needs no dependency, and the standard library takes it in `sleep` and timeouts. A published crate takes `Duration`, because `exact_units` is not on crates.io.

It takes 16 bytes where a `u32` took 4, which matters in firmware. Through serde it writes a struct, so a file that held a plain number changes its shape.

### A span with its own scale and storage

`Millis<u32>` has the same bytes as the `u32` it replaces, and serde writes the plain number. Adding it to a value in microseconds converts exactly or does not compile. Use it in firmware and in serialized types.

### A point in time

A value such as `now_ms` is a point in time. `UnixMillis<u64>` counts from the Unix epoch, and `DeviceMillis<u64>` counts from boot. Subtracting two points gives a span, and adding two does not compile.

### A span in a known range

When the code checks a range, such as a timeout of at most 5 s, the range belongs in the type. The type refuses a value out of range where it is made. [exact-units-bounds](lints/C0035.md) (C0035) suggests the bounds.

## What a dependency on exact_units costs

A crate without `exact_units` builds longer. The times are for a minimal crate on a loaded 14-core machine, so they are upper estimates.

| Way | Crates added | Clean debug build | Clean release build |
|---|---|---|---|
| `core::time::Duration` | 0 | +0 s | +0 s |
| `exact_units`, feature `time` | 1 | +4.9 s | +7.1 s |
| Features `time` and `q` | 2 | +7.4 s | +9.6 s |
| Features `time` and `serde` | 8 | +10.8 s | +12.0 s |

A crate that already depends on serde pays less for the last row.

## Levels in the tiers

The size tiers set C0033 to `deny` and list the time words in its parameter `core`. A finding on another word, such as `flash_kib`, is reported at `warn`. To deny every quantity:

```toml
[lints.exact-units-quantity]
core = ["*"]
reason = "every quantity is typed in this repo"
```

Two sets go further. No size tier holds them, so a project names the one it wants: `extends = ["medium", "units-strict"]`.

| Set | Lints | Reports |
|---|---|---|
| [units](tiers/sets.md#units), in every size tier | C0033, C0035 | quantities in fields, constants and signatures; ranges the code enforces |
| [units-strict](tiers/sets.md#units-strict) | C0034, C0043 | indices, counts and sequence numbers; a number printed or parsed beside its unit |
| [units-paranoid](tiers/sets.md#units-paranoid), extends `units-strict` | C0036 | quantities inside function bodies: locals, casts, comparisons |

Old findings go into [the baseline](baseline.md), so only a new plain time fails the run.
