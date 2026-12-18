## Why

A flat `crates/` folder reads well up to a few dozen crates: prefixes group them, and the listing fits a screen. Past that the listing stops telling what the parts are, and finding a crate means knowing its name. A large workspace puts its crates in layer folders (`crates/<layer>/<crate>`), and a layer of about a hundred crates or more splits once more by discipline (`crates/engines/rf/<crate>`), never deeper ([crate-folder-layer](G0011.md)).

The lint counts the crate folders directly inside each folder that holds crates. A folder named after a layer of the [crate map](../map.md), or inside one, is held to `max-crates`; any other folder, such as a flat `crates/`, to `max-flat`.

## Near the limit

A folder past `warn-share` of its limit (0.9 by default) gets a warning before the limit itself, naming what is left: `crates holds 74 of 80 crate folders, 6 left`. The warning never fails the run, and a [baseline](../baseline.md) never records it. `warn-share = 1` turns it off; [crate-lines](S0001.md#near-the-limit) explains it in full.

## Split or exception

A regrouping helps when it follows a real seam: the layers of the crate map for a flat folder, and the disciplines within a layer for a layer folder. Each group is then a folder that tells what its crates are for.

A folder whose crates form one cohesive set, where any grouping would separate crates that change together, would only scatter if regrouped. Ask its owner for a raised limit instead, with a reason and an expiry:

```toml
[lints.crate-folder-size]
max-crates = 140
reason = "the drivers layer: one crate per chip, all built and released together"
expires = "2027-06-30"
```

Never move crates only to pass the lint.

## How to fix

A flat folder past `max-flat`: give every crate its layer folder, as the map's layers say, and update the `members` globs. A layer folder past `max-crates`: give its crates a `discipline` in the map and move each into `crates/<layer>/<discipline>/<crate>`.
