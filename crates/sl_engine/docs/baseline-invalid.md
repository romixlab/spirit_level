## Why

The baseline, `spirit_level.baseline.toml`, records findings that are known and not fixed yet: each is reported at `warn` at most, so only new ones fail the run. An entry the check cannot read holds nothing, and its finding fails the run again without saying why. An entry that names no lint (a typo, a retired lint) holds nothing either. An entry past its expiry has had its time: the finding is reported at its lint's level again, and this finding says which entry ran out.

## The form

```toml
reason = "findings from before the time core went to deny"

findings = [
  { lint = "exact-units-quantity", crate = "a", item = "a::Config::timeout_ms", expires = "2027-06-30" },
  { lint = "exact-units-quantity", crate = "a", item = "a::poll", expires = "2027-06-30", reason = "added with the poll API" },
]
```

`spl baseline write` makes the file; the book's baseline page explains each key.

## How to fix

Correct the entry, or, for an expired one, fix the finding and run `spl baseline prune`. Renewing an entry means a new expiry, written by hand, with a reason.
