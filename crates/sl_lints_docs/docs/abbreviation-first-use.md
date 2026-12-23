## Why

A reader who meets an abbreviation they do not know stops and looks for its meaning. Readers arrive on any page from a search or a link, so the meaning has to be on that page. Spelling the abbreviation out in prose ("personal computer (PC)") slows every reader who knows it, and repeats on page after page.

So a project sorts its abbreviations into two lists:

| List | Holds | In the book |
|---|---|---|
| the lint's `known` and `also-known` parameters in `spirit_level.toml` | abbreviations every reader knows: `PC`, `USB`, `CPU` | written plain, no tooltip |
| the book's `docs/abbreviations.toml` | every other abbreviation, with its long form: `CAN = "Controller Area Network"` | written plain; the long form shows on hover |

The lint flags an abbreviation in neither list, at its first use on a page. It also flags prose that spells out an abbreviation of either list. Prose never carries the long form: the book shows it. An abbreviation in both lists is no finding: the book shows its long form, and spelling it out is judged against that long form.

`known` holds common software and networking terms by default: `CRC`, `FIFO`, `UUID`, `GUI`, `UTC`, and more. The `embedded` tier adds hardware and firmware terms to `also-known`: `GPIO`, `I2C`, `UART`, `DMA`, `MCU`. Names such as `QEMU` and niche terms stay out. A repo adds its own terms to `also-known`. Its strings add to what the tiers give, so the defaults need no copy:

```toml
[lints.abbreviation-first-use]
also-known = ["DFU", "OTP"]
reason = "every reader of these firmware docs knows them"
```

Setting `known` replaces the default list.

The lint reads a word of two to six capitals and digits, with at least two capitals and at most one digit, as an abbreviation: `PWM`, `I2C`, `MCUs`. A word with more digits is a part number (`STM32`). It counts as spelled out when words stand next to it in parentheses, either way round, and are its long form or have initials that hold its letters in order. "USB (two ports)" is no long form. "Stands for", "short for" or "means" after it spell it out too. A file name such as `AGENTS.md`, inline code, the text of a link and words written in capitals for stress (`MUST`, `NOT`) are not abbreviations.

The finding is a candidate: some words in capitals are names, not abbreviations.

```markdown
The CAN bus links the boards.                       <!-- flagged while CAN is in neither list -->
The Controller Area Network (CAN) links the boards. <!-- flagged: spelled out -->
A personal computer (PC) reads the log.             <!-- flagged: PC is known -->
The CAN bus links the boards; a PC reads the log.   <!-- right, with CAN in abbreviations.toml -->
```

## Long forms on hover

The book shows the long forms with the abbreviations extension of the book kit [vhrd_zensical](https://github.com/vhrdtech/vhrd_zensical) and Python-Markdown's `abbr` extension. Both go into `zensical.toml`:

```toml
[project.markdown_extensions]
abbr = {}
"vhrd_zensical.abbreviations" = {}   # file = "docs/abbreviations.toml" by default
```

The extension reads the file at each build and marks every listed abbreviation in a page as `<abbr title="long form">`. The lint reads the same file, through the extension's settings; a book without the extension has no long forms. A book with one configuration file per language, such as `zensical.en.toml` and `zensical.ru.toml`, gives the long forms of all of them.

## Pages in another repo's book

Pages that `[docs.book]` puts into a book another repo builds take their long forms from that book ([reading](../reading.md#pages-of-another-repos-book)). The lint reads the book's settings in the `repo` checkout, and from them its abbreviations file:

```toml
[docs.book]
dir = "docs"
at = "docs/std_library"
repo = "../wire_weaver"    # the checkout of the repo that builds the book
```

Without `repo`, or with no checkout there, as in CI, those long forms are unknown. The pages' abbreviations in neither list are then not judged; a spelled-out one of `known` still is. A candidate finding on `[docs.book]` says the book's long forms are not read. The theme's `content.tooltips` feature shows the title as a tooltip. Inline code and code blocks keep the abbreviation as written. A page outside the book, such as a README on a forge, shows the abbreviation without its long form.

## How to fix

- An abbreviation every reader of the project knows: add it to `known`.
- Any other: add it to the book's `docs/abbreviations.toml` with its long form, and write the abbreviation alone.
- A spelled-out one: delete the long form from the prose.

```toml
[lints.abbreviation-first-use]
level = "deny"
reason = "common abbreviations plain, the rest with their long form on hover"
known = ["PC", "USB", "CPU"]
```

```toml
# docs/abbreviations.toml
CAN = "Controller Area Network"
SD = "Secure Digital"
```
