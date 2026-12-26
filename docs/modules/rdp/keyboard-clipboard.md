# RDP: keyboard and clipboard

Read this before changing `keyboard.rs` or the module `clip`. All of this is for Windows and has to be tried there, see
[testing on Windows](../../development/testing/windows.md).

## Keyboard

- A hook (`WH_KEYBOARD_LL`) on its own thread takes the keys while the RDP screen has the focus.
- `device_event_filter(Always)` in `lib.rs` is required. Windows does not call the hook of a program that also listens to
  raw input, which Tauri does by default.
- The hook calls `CallNextHookEx` **first**, so Vietnamese input tools such as Unikey work on the key before it is sent.
- Characters of these tools come as `VK_PACKET` and are sent as text (`Input::Text`).
- Shift and Ctrl also reach this computer, because those tools need them.
- Windows does not let a program take Win+L and Ctrl+Alt+Del.
- "the hook was not called" in the log means that the page sends the keys instead, without the shortcuts of the system.

## Copying files

- Needs `with_file_transfer(.., true)` and `set_announce_while_active(true)`.
- Dropping files on the screen (`rdp_drop`) puts them on the clipboard, clicks where they were dropped and sends Ctrl+V.
