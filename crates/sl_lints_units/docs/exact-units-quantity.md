## Why

A plain integer named `timeout_ms` relies on every reader and every caller to honour the `_ms`. Nothing stops a value in microseconds from being passed in, or a voltage in millivolts from being added to one in volts. The compiler sees two `u32` values and accepts both mistakes.

[exact_units](https://exact.vhrd.tech) puts the unit, the scale and the storage into the type. A `Fixed<Second, Milli, u32>` has the same bytes as the `u32` it replaces, but adding it to a value in microseconds converts exactly or does not compile. Dimensionless quantities belong here too: a percentage, a ppm offset, a duty cycle or a gain is a `Fixed<Ratio, ..>`, so a duty in percent cannot be read as one in permille.

## What the lint reads

The lint looks at struct and enum fields, enum variants that hold one number (`Timeout(u32)`), constants, statics, function parameters and function results. Their type is a plain number, or one inside a wrapper: `Option`, `Vec`, an array, a slice, a `Result`, a `Range`, a tuple of one number type, `NonZero` and the atomics. It reports a name in one of two ways:

- The name ends in a unit word from `units` (`timeout_ms`, `vbat_mv`, `latency_ms_max`, where `max` is a qualifier). The message names the type that holds that unit.
- The name holds a quantity word from `words` (`timeout`, `voltage`, `gain`) but no unit. The message names the type, with the scale `P` left for you to choose.

A name `X_per_Y` that ends in a unit is a rate: `tx_bytes_per_s` is a `Fixed<Per<Byte, Second>, One, T>`, and `samples_per_s` a `Fixed<Per<Of, Second>, One, T>`, where `Of` is what is counted. A name `X_from_Y` between two units, such as `MS_FROM_S`, is a conversion factor and holds no quantity of its own; [exact-units-in-bodies](C0036.md) is the lint for those.

A time whose name holds a word of `points` (`now_ms`, `created_at_s`) is a point in time, unless a word of a span is in it too (`now_latency_ms`). The suggestion is a point type of `exact_units::origins`: `UnixSecs`, `UnixMillis`, `UnixMicros` or `UnixNanos` for a time since the Unix epoch, `DeviceMillis` and its siblings for a time since boot.

A name that says neither takes its unit from what reads it, then from its doc comment:

- `Duration::from_millis(n)` and the other constructors give the unit of a parameter, a constant or a field (`self.wait`) passed to them.
- A doc comment names the unit as `in ms`, `, bytes` at the end of a line, `(ms)`, or a first word such as `Seconds since boot`. The parameter `doc-units` lists the words. A finding from the doc comment alone reports at `warn` at most.

A byte buffer (`&[u8]`, `Vec<u8>`, `[u8; 4]`) holds bytes, not a quantity, and passes whatever its name. So does a name that ends in a unit with no type in the table, such as `frame_size_px`, or in the plural of a qualifier, which counts things: `MAX_RATE_LIMITS`. Trait implementations are skipped, because the trait owns their signatures; so are `extern` functions and FFI declarations. Test code is not checked, nor every crate of a test layer (`test = true` in the [crate map](../map.md#test-layers)). The lint reads names only, so each finding is an estimate.

```rust
pub struct Config {
    pub timeout_ms: u32,          // reported: Fixed<Second, Milli, u32>
    pub fan_duty_pct: u8,         // reported: Fixed<Ratio, Centi, u8>
    pub voltage: u16,             // reported: Fixed<Volt, P, u16>
    pub tx_bytes_per_s: u32,      // reported: Fixed<Per<Byte, Second>, One, u32>
    pub now_ms: u64,              // reported: UnixMillis<u64> or DeviceMillis<u64>
    pub poll_ms: AtomicU32,       // reported: keep it private, behind methods that take Millis<u32>
    /// How long a write may take, in ms.
    pub write: u32,               // reported: Fixed<Second, Milli, u32>
    pub timeout: Millis<u32>,     // passes
    pub payload_bytes: Vec<u8>,   // passes: a byte buffer
}
```

A value whose type already holds its unit is reported when its name repeats the unit: `timeout_ms: Millis<u32>`, `retry_delay_s: Duration`. The type holds the unit, so the name drops it; a name that repeats it is wrong once the type changes to another scale. A field of a type that derives `Serialize` or `Deserialize` keeps the name a file or message fixes with `#[serde(rename = "timeout_ms")]`. A function whose name converts to the unit (`as_millis`, `to_secs`) passes. `Bytes` without a type parameter is taken for the `bytes` crate's buffer and passes.

When the crate gives the value a range, the suggestion carries it as bounds. A range comes from a doc comment (`0 to 100`), an assertion, an early return, or a `clamp` assignment; see [exact-units-bounds](C0035.md).

## Storage

The suggested type keeps the number's own storage: `timeout_ms: u32` becomes `Fixed<Second, Milli, u32>`. `exact_units` stores `u8` to `u64`, `i8` to `i64`, `f32` and `f64`, so a number of another type takes one of these:

| Number | Suggested storage | Why |
|---|---|---|
| `usize`, range known | the narrowest of `u8` to `u64` that holds the range | the range is the only limit on the value |
| `usize` | `u64` | it holds every `usize` on any target; take a narrower one where the value is known to fit |
| `isize` | the same choice among `i8` to `i64` | as for `usize` |
| `u128`, `i128` | `u64`, `i64` | no wider storage exists; a `Duration::as_millis` fits for millions of years |

The same holds for `NonZeroUsize`, `AtomicUsize` and the other wrappers. A bound past the top of `i64` is a `RangeU64`, not a `Range`. Where the value arrives as a `usize`, for example from `len()`, convert it with `u64::try_from`.

## How to fix

A time span has a type in `core`: `core::time::Duration` needs no dependency, at 12 or 16 bytes where the plain number took 4 or 8. A published crate takes `Duration` for time, because it cannot depend on `exact_units`, which is not on crates.io; the help of a time finding in a published crate names only `Duration`.

1. Add `exact_units` to the crate's dependencies, with the feature of the unit group (`time`, `electrical`, `dimensionless`).
2. Replace the plain type with the suggested one, and drop the unit word from the name: `timeout: Millis<u32>`.
3. Where the suggestion leaves `P`, pick the scale the value is stored in: `One`, `Milli`, `Micro`, or a `Rational` for a register step.
4. No unit type is atomic: an atomic stays private, with methods that load and store the unit type.

## Levels

The parameter `core` lists the words whose findings keep the lint's level. A finding on any other word is reported at `warn` at most, so a tier can fail a run on one group of quantities while the rest only warn. The default `["*"]` keeps every word. The tier set `units`, in every size tier, sets the lint to `deny` with `core` set to the time units and words: time has a type without a dependency, `core::time::Duration`. A project that denies every quantity sets `core = ["*"]`. [Units in types](../units.md) says how to choose the type.

A project that keeps units in names instead turns this lint off. Then [unit-suffix](C0018.md) runs and checks that each name carries its unit.
