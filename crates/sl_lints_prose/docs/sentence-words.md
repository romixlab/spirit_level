## Why

Long sentences are where readers lose the thread. Agents write them by joining clauses with commas and "which". Short sentences are read once and understood.

Paragraphs and list items of the Markdown files in `files` are split into sentences after `.`, `!` or `?` followed by a space. Headings, tables, quotes and code are not checked. A sentence with more than `max-words` words is reported.

A dot ends no sentence after an abbreviation such as `e.g.` or an initial such as `J. Smith`. After a number or a single letter, such as the unit in `0.01 K.`, it ends one only before a capital letter. A capitalised "No." before a number (`No. 5`) is the abbreviation; lowercase "no." is the word and ends its sentence.

A fence closes only on a run of at least as many backticks or tildes as opened it, as `CommonMark` has it: a longer fence holding a shorter one is no prose, start to end.

Inline code is no text, a code span that goes on over a line end included.

HTML tags, their attributes and comments are no words: only the text between tags counts. A snippet include (`--8<-- "file"`) is no text.

## How to fix

Split it. Cut what changes nothing for the reader. Make several facts a list.
