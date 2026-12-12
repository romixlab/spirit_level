## Why

A guide is read from start to end, and a reference page is opened to look one thing up. The limits differ: a guide of 2,000 words needs figures and short runs of paragraphs, a list of functions does not. `spl` judges a page as a guide unless something says otherwise (see [Kinds of page](../reading.md#kinds-of-page)), so a reference page that nothing names gets findings that make no sense for it.

The lint reports three cases.

**A page looks like a reference page, and nothing says its kind.** The measure is the layout: the share of the page that its items, tables, and code blocks make, against its paragraphs. An item is a section heading or a list item that opens with inline code, such as `` ### `read` ``. The finding is a candidate. It never fails a run, and the page stays a guide until somebody says its kind.

**The front matter holds a `kind` that names no kind of page.** A value such as `kind: api` would otherwise be ignored without a word.

**The navigation of the book was not read.** The pages of a `[docs.book]` folder take their kind from the book that another repo builds. Where that repo is not checked out, or `repo` does not name it, only front matter and path patterns say the kind. The lint says so once, as a candidate.

## How to fix

Write the kind in the page's front matter. It stays with the page in whatever book includes it:

```markdown
---
kind: reference
---

# ww_gpio
```

The other values are `guide` and `record`. A page that looks like a reference page and is meant to be read through gets `kind: guide`, which ends the finding.

Where many pages are concerned, list them under a Reference section of the book's navigation, or match their paths with `reference` in the `[docs]` table.
