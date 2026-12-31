## Why

An agent sees the abilities of an area as a list, or the few that match its search. It picks by the first words. A line that starts with what one does is found and compared at a glance; a long one, or a second sentence, costs every session that reads the list.

```yaml
# fails: starts with "A", not with a verb
can: A DBC file of the project turns the frames of a bus into messages.
# passes
can: Turn frames into messages and signals by a DBC file.
```

The lint knows no grammar: it reports a first word from the list `not-verbs`, such as an article or a pronoun. Another noun at the start goes unseen. `lacks` is held to one sentence too.

## How to fix

Start `can` with a verb and keep one sentence of at most `max-words` words. What is missing goes into `lacks`, other names for the thing into `words`.
