## Why

A book that turns on the glossary extension (`vhrd_zensical.glossary` of the book kit, see [References in prose](../refs.md)) shows a term's definition when the reader points at `[[term]]`. A reader arrives in any section, from search or a link, and needs that card where the section first uses the term. Marking every use would underline half of every page, so the rule is one mark per section, at the first use.

The lint reads the glossary the book's settings name and every page the book builds. In each section, the prose between two headings, a term written plainly but never marked is reported at its first use. Every form of a term counts (`forms` in the glossary), longer terms are matched first. Inline code and the text of links are not read, since no mark can go inside them: a chapter link such as `[Pieces](pieces.md)` is no use of the term.

The words are matched without regard to sense, so the finding is an estimate: "blocks the thread" reads as the term "block". A term that is also an everyday word goes into `ignore` by its name, and needs no mark anywhere. Where only some turns of speech use the word in its everyday sense, `ignore` takes those phrases instead:

```toml
[lints.glossary-terms]
level = "deny"
ignore = ["clock", "points into", "point of view", "step by step"]
```

An entry that is no term's name is a phrase. It is matched as whole words, whatever the case, before the terms are: its words are no use of a term, and the term still counts everywhere else. With the term "point", "points into the buffer" is then silent and "a point on the line" is still reported.

## How to fix

Write the first use in the section as `[[pieces]]`, or `[[the end of the piece|tail]]` to show other words. Where the word does not mean the term, waive that line or rephrase it.
