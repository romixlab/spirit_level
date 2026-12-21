## Why

A feature's summary is what the index, a tooltip and a website card show: one sentence that says what the feature does. A long summary is cut wherever it is shown, and readers skim past it.

```yaml
# fails: 31 words
summary: The empty timeline's Try the demo stops the loop and opens every scene as an untitled project to explore, each scene a tape, and the timeline glides to the span the scenes cover.
# passes
summary: The empty timeline's Try the demo opens every scene of the loop as a tape of an untitled project.
```

## How to fix

Keep one sentence of at most `max-words` words; the details go into the body below the front matter.
