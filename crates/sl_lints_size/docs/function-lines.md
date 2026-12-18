## Why

A function longer than a screen is read in parts and changed without seeing all of it. Long functions are where state machines hide and where edits collide. Test functions are not counted.

## Tightening the limit

`target-lines` sets a lower limit to move toward. A function above the target but within `max-lines` is reported as a warning, even where the lint denies, so the limit can come down one step at a time without a flood of failures:

```toml
[lints.function-lines]
max-lines = 150
target-lines = 120
```

When the warnings are gone, `max-lines` takes the target's value and the target moves on.

## Near the limit

A function past `warn-share` of its limit (0.9 by default) gets a warning before the limit itself, naming what is left: `foo::run has 138 of 150 code lines, 12 left`. The warning never fails the run, and a [baseline](../baseline.md) never records it. `warn-share = 1` turns it off; [crate-lines](S0001.md#near-the-limit) explains it in full.

A function past `target-lines` gets the target's warning instead of this one.

## Split or exception

A split helps when it follows a real seam: steps that each have a name of their own, or the arms of a long `match` that each do a separate job. Each step then becomes a function.

A function that is one cohesive thing, such as one flat table of cases or one state machine's single `match`, would only scatter if split. Ask its owner for a waiver instead, with a reason and an expiry:

```rust
// spirit-level: allow(function-lines) expires=2027-06-30 one table of the protocol's commands, in the spec's order
fn command(code: u8) -> Command {
```

Never split a function only to pass the lint: helpers with no meaning of their own make it harder to read.

## How to fix

Name the steps and make each a function; a long `match` often wants one function per arm.
