# Continuing a transfer

Read this before changing `run` in `transfer.rs`. The danger is a file made of two halves that is reported as done.

- A download is written to `<name>.<id>.devqn.part` and renamed at the end. An upload is written to the target itself.
- A transfer goes 2 MB back before it continues (`STEP_BACK`), as the end may be damaged. Smaller files start over.
- **Only continue what we wrote.** `Item` remembers it:
  - `begun`: an attempt has got as far as copying
  - `foreign`: size of what was at the target before us. While it is still that size, there is nothing to continue
  - `wrote`: how much we may have written at most. A longer file is not ours
  - `adopted`: the user chose to continue their own partial file. That is allowed once
- The id keeps downloads to one name apart. Uploads have no partial file, so when another one starts writing to the same
  target, `take_over` makes the stopped ones start over.
- `SLACK` (1 MB) is what SFTP may have written but not yet counted. Without it, a paused transfer starts over each time.
- If the size or time of the source changed, start over.
- At the end the sizes are compared. A source that grew, like a log, is fine. One that shrank is an error.
