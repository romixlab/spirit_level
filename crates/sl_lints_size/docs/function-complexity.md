## Why

Cyclomatic complexity counts the independent paths through a function: 1, plus one for each `if`, loop, `?`, `&&`, `||` and each `match` arm after the first. Above about 15 a function cannot be tested path by path or held in one's head.

## Near the limit

A function past `warn-share` of its limit (0.9 by default) gets a warning before the limit itself, naming what is left: `foo::decide has cyclomatic complexity 14 of 15, 1 left`. The warning never fails the run, and a [baseline](../baseline.md) never records it. `warn-share = 1` turns it off; [crate-lines](S0001.md#near-the-limit) explains it in full.

## Split or exception

A split helps when it follows a real seam: branches that each answer a separate question move into functions of their own, and a chain of conditions becomes a table or an enum with methods.

A function that is one cohesive decision, such as one protocol's state transitions, would only scatter if split. Ask its owner for a waiver instead, with a reason and an expiry:

```rust
// spirit-level: allow(function-complexity) expires=2027-06-30 the link's state transitions, one arm per state
fn step(state: State, event: Event) -> State {
```

Never split a function only to pass the lint: a branch moved out without a meaning of its own hides the decision.

## How to fix

Pull branches out into functions, turn chains of conditions into a table or an enum with methods, return early instead of nesting.
