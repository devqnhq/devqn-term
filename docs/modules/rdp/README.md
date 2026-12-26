# RDP

Read this before changing the remote desktop. The app has its own engine, IronRDP, see
[decision 0001](../../decisions/0001-single-rdp-engine.md). Code: `rdp.rs`, `picture.rs`, `keyboard.rs`, `Screen.svelte`.

- [keyboard-clipboard.md](keyboard-clipboard.md): shortcuts, Vietnamese keyboards, copying files

## Picture

- `picture.rs` collects every piece in a buffer and marks the 64x64 tiles that really changed. The page gets whole frames,
  draws once and asks for the next one with `rdp_ack`. **Do not send single pieces:** a server can send tens of thousands
  within seconds.
- The graphics channel (EGFX) is on, H.264 is off.
- Compression must stay off (`with_compression(false)`). With it, the session hangs while signing in or resizing.
- If signing in takes more than 25 seconds, the error names the step it was at.

## Changed libraries

`src-tauri/vendor` has three IronRDP crates with a fix each. Their `README.devqn.md` says which. Remove a copy when a
released version has the fix.

| Crate | Fix |
| --- | --- |
| `ironrdp-pdu` | Accepts valid 512-bit licensing keys |
| `ironrdp-connector` | Skips what servers send while the window is resized |
| `ironrdp-async` | Keeps data of other channels meanwhile |

## Finding a problem

The log is `logs/rdp-<date>.log` in the data folder. It names steps and timings, but no addresses, users or passwords.
Keep it that way.
