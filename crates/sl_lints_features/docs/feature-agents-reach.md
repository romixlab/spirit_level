## Why

An agent goes from the line of an ability straight to a command. An entry it cannot look up costs it a failed call or a guess. A prefix of one level, such as `data`, names half the app, so it counts as no command.

| Form | Example |
|---|---|
| A command, or a prefix of two levels or more | `session.can.dbc`, `session.can` |
| One variant or kind of a command, after a `#` | `session.analyses.start#Filter`, `layouts.open_widget#can-bus` |
| A call of the command line | `scopewright export` |
| Only by hand, in the window | `window` |

The lint checks the form alone. Whether a command and its variant exist is for a test of the project, which knows its commands.

The area is one lower-case word. With `areas` set, it is one of that list, so a typo does not open an area of its own.

## How to fix

Write the command as the app's own help names it. Several ways to the same ability are several entries.
