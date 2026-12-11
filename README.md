# FreeCode

FreeCode is a source build of [LarpCode](https://github.com/Tazmyan/LarpCode)
(an OpenCode fork) hardened so every external connection leaves through a
bundled Tor process. It replaces `opencode-manager` in this flake: the flake now
ships one package, `freecode`, and it is the default output.

- Upstream: https://github.com/Tazmyan/LarpCode
- Base version: 1.0.2 (OpenCode 2.3 wire protocol)
- Platforms: `x86_64-linux`, `aarch64-linux`

## What the hardening changes

`freecode.nix` builds upstream LarpCode and applies `freecode-anon.patch`.
LarpCode only sent `opencode.ai` traffic through Tor. FreeCode removes that
allowlist:

- Every non-loopback `fetch`, including the global override, goes through Tor
  SOCKS5. This covers model providers (including BYOK), model catalogs, update
  lookups, auth, and plugins.
- `HTTP_PROXY`, `HTTPS_PROXY`, and `ALL_PROXY` point at Tor's HTTP CONNECT
  tunnel, so Bun's native fetch, WebSocket clients and child processes inherit
  the same route.
- Tor binds an `HTTPTunnelPort` next to SOCKS5 and the control port. A stale Tor
  without the tunnel is shut down and replaced instead of being reused with a
  dead proxy port.
- There is no direct path around Tor. If Tor is not running or cannot
  bootstrap, the request fails instead of leaking from your real address. The
  wrapper sets `LARPCODE_FORCE_TOR=1` and `LARPCODE_EGRESS=tor`, so this is
  always on.
- A free-pool refusal no longer ends the session. When opencode.ai returns
  `FreeUsageLimitError`, the request is rerouted to a fallback provider with
  the conversation history intact, so the next prompt in the same session keeps
  working. Set a DeepSeek key (`LARPCODE_DEEPSEEK_KEY`, `DEEPSEEK_API_KEY`, or
  the console credential) for full-history, tool-capable replies; without one,
  the anonymous Pollinations endpoint receives a trimmed recent context. The
  `Free fallback` setting in the TUI/desktop controls this and is on by default.
- `LARPCODE_CURL_IMPERSONATE` points at nixpkgs `curl-impersonate`, so
  opencode.ai requests carry a real browser TLS fingerprint instead of Bun's
  fixed ClientHello.
- Requests wait for Tor to bootstrap (up to 20 s) instead of failing on the
  first request.

The binary is installed as `freecode`; the help and version output use the
FreeCode name. Internal `LARPCODE_*` environment variables and data paths keep
the upstream names so the fork stays rebasable.

## Projects and history

FreeCode keeps LarpCode's normal data directory, so projects, workspaces and
session history persist across launches. To wipe history and rotate the local
fingerprint and Tor circuit, use the built-in deep reset:

```bash
freecode reset --deep
freecode reset --deep --nuke-credentials
```

## Use it

```bash
nix run github:Matko802/opencode-flake
```

Or install it in a NixOS/home-manager configuration:

```nix
freecode = {
  url = "github:Matko802/opencode-flake";
  inputs.nixpkgs.follows = "nixpkgs";
};
```

```nix
nixpkgs.overlays = [ inputs.freecode.overlays.default ];
```

```nix
environment.systemPackages = [ pkgs.freecode ];
```

## Caveats

- First run migrates your existing `~/.local/share/opencode/opencode.db` to the
  OpenCode 2.3 schema. Back it up first if you still need an older OpenCode
  binary.
- Out-of-process tools that ignore proxy environment variables (for example raw
  SSH or UDP) are not covered. Tor enforcement happens at the app's
  fetch/undici/WebSocket layer, and child processes inherit the proxy env.
- Tor exits are often rate-limited by free model pools. FreeCode reroutes the
  refused request to the fallback provider and keeps the session alive; rotate
  the circuit with `freecode reset --deep` if the fallback is also throttled.
