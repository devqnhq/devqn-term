# Tunnels

Read this before changing port forwarding. Code: `tunnel.rs`, `tunnel_open` in `lib.rs`, `tunnels.svelte.ts`,
`TunnelDialog.svelte`.

- Three kinds: local, remote and SOCKS5.
- Tunnels started from the tunnel window have **their own SSH connection** (`Core.lines`). They need no open session, and
  closing a tab does not stop them.
- When the connection is lost, the tunnel signs in again, waiting 3 seconds and then longer, up to a minute.
- A session can also start tunnels of its own when it opens. It skips those that already run by themselves.
