## Why

`thread_local!` with a `Cell` or `RefCell` is global state in disguise: it works on one thread and silently differs on another, and it hides a side channel between functions that do not pass it. tpm's records store kept drafts in a thread-local side channel that one command filled and another read.

The state of a fork handler is not reported: a function registered with `pthread_atfork` takes no argument, so what one handler hands the next in the forking thread can only sit in a thread-local or a static. Every thread-local and static that the file's handlers name, directly or through the file's functions they call, counts as theirs.

## How to fix

Pass the state down the call tree (a context argument). A per-thread buffer that only its own thread writes and a rare reader dumps is a fine use: say so in a waiver.
