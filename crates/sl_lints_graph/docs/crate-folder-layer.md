## Why

A workspace past about a hundred crates is hard to browse as one flat `crates/` folder: the listing stops telling what the parts are. Folders by layer make the map visible in the tree, and a layer of about a hundred crates or more splits once more by discipline. The map decides the path, so the tree and the map never disagree:

| Workspace | Path |
|---|---|
| small | `crates/<crate>` |
| large | `crates/<layer>/<crate>` |
| a large layer | `crates/<layer>/<discipline>/<crate>` |

Never deeper: a third folder level is a sign the layers are cut wrong.

A flat workspace passes. Once any crate sits in a layer folder, or the map gives any crate a `discipline`, every mapped crate under the root sits in its layer folder. Only the crates that are not [left out](../configuration.md#leaving-code-out) count: an excluded crate's folder neither makes the workspace layered nor is reported.

```toml
[map.crates]
it_fem = { layer = "kernel" }                      # crates/kernel/it_fem
it_antenna = { layer = "engines", discipline = "rf" } # crates/engines/rf/it_antenna
```

### Macro crates

A macro crate (`foo_macros`, `foo_derive`) is in a lower layer than the crate it serves, yet the two change together. It may sit beside its users while every crate that uses it is in one layer. With users in more than one layer it sits in its own layer's folder, like any other crate.

| Crate | Folder |
|---|---|
| `foo_macros`, every user in layer `model` | `crates/model/`, or its own layer's |
| `foo_macros`, users in `model` and `app` | its own layer's only |
| `foo_macros_fail`, its compile-fail tests | beside `foo_macros` where that sits beside its users, or its own layer's |

The users are the workspace crates that depend on the macro crate, in any dependency table, nested workspaces of the map included. The compile-fail test crate does not count. While no crate depends on it yet, the users are the crate it is named after and the crates its compile-fail test crate depends on. Where one layer is split by discipline, the folder of any user is right.

## How to fix

Move the crate to the folder its map entry names (a macro crate: that folder or its users'), and update the `members` globs (`crates/*/*`, `crates/*/*/*`). When the folder is right and the map is wrong, fix the map. [crate-folder-size](S0006.md) says when a folder has grown too big.
