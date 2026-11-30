# Tapes

A tape is written in [[pieces]]. Each piece ends in its [[content hash]], which a reader checks.

The clock of a tape counts time. The term `piece` in code is not prose.

## Links

The next chapters are [The clock](#resuming) and [Pieces and their content hash](#resuming). Read them piece by piece.

## Resuming

After a crash the writer reopens [[the last file|piece]], and every later piece goes on from it.

## The recorded exchange

??? example "A resumed write"

    --8<-- "transcripts/2C-PIECE-STEP.md"
