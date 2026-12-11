# opencode-flake

Two packages ship from this flake:

- `larpcode` (default) — a source build of
  [LarpCode](https://github.com/Tazmyan/LarpCode), an OpenCode fork, hardened so
  every external connection leaves through a bundled Tor process. This is the
  anonymized base.
- `opencode-manager` — the older self-updating OpenCode downloader, kept for
  normal (non-anonymous) version management.

## LarpCode fork

`packages.larpcode` builds LarpCode 1.0.2 from upstream and applies
`larpcode-anon.patch`. The patch removes the original allowlist that only sent
`opencode.ai` traffic through Tor:

- Every non-loopback `fetch` (in-process and the global override) goes through
  the Tor SOCKS5 port, including BYOK providers, model catalogs, update checks,
  auth, and plugins.
- `HTTP_PROXY`, `HTTPS_PROXY`, and `ALL_PROXY` point at Tor's HTTP CONNECT
  tunnel, so Bun's native fetch, WebSocket clients and child processes inherit
  the same route.
- Tor binds an `HTTPTunnelPort` next to SOCKS5 and the control port. A leftover
  Tor without the tunnel is shut down and replaced instead of being reused with
  a dead proxy port.
- There is no direct fallback. If Tor is not running or cannot bootstrap, the
  request fails instead of leaking from your real address. The wrapper sets
  `LARPCODE_FORCE_TOR=1` and `LARPCODE_EGRESS=tor`, so this is always on.
- Requests wait for Tor to become ready (up to 20 s) instead of failing during
  the first bootstrap.

The fork keeps LarpCode's normal data directory, so projects, workspaces and
session history are persistent and visible across launches, exactly like
LarpCode. When you want a clean identity, use the built-in deep reset, which
wipes sessions/projects/events and rotates the fingerprint and Tor circuit:

```bash
larpcode reset --deep               # wipe history, rotate fingerprint + Tor circuit
larpcode reset --deep --nuke-credentials
```

Tor's data directory defaults to `$XDG_DATA_HOME/opencode/tor`. The Tor binary
comes from nixpkgs through `LARPCODE_TOR_BIN`.

```bash
nix run github:Matko802/opencode-flake
```

## opencode-manager

A small Nix package that installs a self-updating OpenCode manager. The Nix
store only contains the manager script; the actual OpenCode binary is fetched
from official release tarballs into `~/.opencode`.

- Upstream: https://github.com/sst/opencode
- Tarballs: official `@opencode/cli-<platform>` packages from the npm registry
- Manager install dir: `${OPENCODE_HOME:-~/.opencode}`
- Platforms: `x86_64-linux`, `aarch64-linux`

The package provides two commands:

- `opencode` launches OpenCode, installing the latest release on first run and
  offering updates before later launches.
- `opencode-manager` manages installed versions, with an interactive picker:

```text
  opencode version manager
  installed 2.1.4   latest 2.2.1

  ❯ 2.2.1  latest
    2.2.0
    2.1.4  installed
    2.1.3
    ...

  ↑/↓ choose   enter install   q quit
```

Downloads use an animated colored progress bar that stays on one line and
restores the cursor cleanly, including on Ctrl-C.

## Use in your NixOS flake

```nix
opencode-manager = {
  url = "github:Matko802/opencode-flake";
  inputs.nixpkgs.follows = "nixpkgs";
};
```

```nix
nixpkgs.overlays = [ inputs.opencode-manager.overlays.default ];
```

```nix
environment.systemPackages = with pkgs; [
  larpcode # hardened LarpCode fork, Tor-only egress
  # opencode-manager # optional legacy manager
];
```

## Manager commands

```bash
opencode-manager                 # interactive version picker
opencode-manager select          # interactive version picker
opencode-manager status          # show installed and latest versions
opencode-manager versions        # list installable stable versions
opencode-manager update          # install the latest version now
opencode-manager install 2.2.0   # install a specific version
opencode-manager check           # exit 0 when an update is available
opencode-manager version         # print the installed version
opencode-manager path            # print the installed binary path
opencode-manager anonymous       # run opencode anonymously through Tor
opencode-manager anonymous on    # anonymize every opencode launch
opencode-manager anonymous off   # stop anonymizing opencode launches
opencode-manager anonymous status
opencode-manager anonymous reset [profile]
opencode-manager anonymous history
```

The picker supports arrows, `j`/`k`, Page Up/Page Down, Home/End, Enter to
install, and `q` to quit. When stdin is not a terminal it prints the version
list instead.

## Anonymous mode

Anonymous mode gives every launch a fresh local identity and routes its
HTTP(S) traffic through Tor. It fails closed: if Tor cannot start, OpenCode is
not launched, so traffic never falls back to your normal connection.

```bash
opencode-manager anonymous            # one anonymous launch
opencode --anonymous                  # same thing, shorter
opencode --anonymous-profile work     # keep a named anonymous identity
opencode-manager anonymous on         # always anonymous
opencode-manager anonymous off        # back to normal launches
opencode-manager anonymous reset work # wipe a profile and rotate Tor
opencode-manager anonymous history    # list session backups
```

What it does:

- Uses a throwaway XDG data/config/cache/state tree, so sessions, projects,
  logs, and the local service password do not survive the run. Named profiles
  (`anonymous profile <name>`) keep that tree under `~/.opencode/anonymous/`
  until `anonymous reset`.
- Temporary launches save a session-only SQLite snapshot to
  `~/.opencode/anonymous/history/sessions-<timestamp>.db` before the throwaway
  tree is deleted. The snapshot keeps sessions, messages, parts, todos,
  attachments, and the project/workspace metadata needed to read them. It drops
  credentials, accounts, machine IDs, kv, events, and other non-session tables.
  `opencode-manager anonymous history` lists the snapshots.
- Disables the background service inside the anonymous tree, so OpenCode
  cannot attach to the normal service and its normal data.
- Starts a private Tor process and forces `HTTP_PROXY`, `HTTPS_PROXY`, and
  `ALL_PROXY` at an HTTP CONNECT listener. Only loopback is excluded.
- Requests `SIGNAL NEWNYM` before launch, so each launch gets a fresh circuit.
- Skips the manager's update check, so the update lookup does not leave from
  your real address.
- Reuses the active `OpenCode Console` free key from your normal profile,
  because the free model pool rejects requests without one. Set
  `OPENCODE_ANONYMOUS_API_KEY` to use a dedicated key, or
  `OPENCODE_ANONYMOUS_USE_FREE_KEY=0` to send no key at all.

Limits you should know:

- The reused free key is the main correlation point: OpenCode can tell that
  anonymous launches share that key, even though they use different XDG trees
  and Tor circuits. Use a separate OpenCode account or a dedicated
  `OPENCODE_ANONYMOUS_API_KEY` if that matters.
- Free models without a key are heavily limited. This is why anonymous mode
  reuses the key by default.
- Provider API keys and accounts still identify you to that provider. Anonymous
  mode is only as anonymous as the model endpoint you choose. Free models are
  the intended route.
- Tor exits are often rate-limited or blocked by the free model pool. Rotate
  the profile or retry later.
- Non-HTTP transports (for example WebSockets or UDP-based integrations) are
  not guaranteed to use the proxy. Do not rely on anonymous mode for hostile
  network conditions.
- Git remotes, repository IDs, and your Git author identity are unchanged.
  They identify the repository or commit author, not the machine.
- The first install and the manager's own version lookups are not anonymized;
  download OpenCode once before relying on anonymous mode. Runtime OpenCode
  traffic is anonymized.
- BYOK keys, `~/.gitconfig`, shell history, and files outside the anonymous
  XDG tree are not isolated. `OPENCODE_API_KEY`, `OPENCODE_PASSWORD`,
  `OPENCODE_DB`, `OPENCODE_CONFIG*`, and `OPENCODE_SESSION_ID` are cleared for
  the anonymous process.

Environment overrides:

- `OPENCODE_ANONYMOUS=1` — enable for this launch.
- `OPENCODE_ANONYMOUS_PROFILE=name` — use a named persistent profile.
- `OPENCODE_ANONYMOUS_MODE=ephemeral|profile`
- `OPENCODE_ANONYMOUS_EGRESS=tor|proxy|direct` — default `tor`; `direct` only
  runs with `OPENCODE_ANONYMOUS_ALLOW_DIRECT=1`.
- `OPENCODE_ANONYMOUS_PROXY=url` — proxy URL for `egress=proxy`.
- `OPENCODE_ANONYMOUS_NO_PROXY=list` — override the loopback-only bypass list.
- `OPENCODE_ANONYMOUS_HISTORY=0` — disable the session backup on exit.
  `anonymous reset` removes profiles but keeps the session backups in
  `~/.opencode/anonymous/history/`.
- `OPENCODE_ANONYMOUS_API_KEY=key` — use a dedicated free key instead of reusing
  the normal profile's `OpenCode Console` key.
- `OPENCODE_ANONYMOUS_USE_FREE_KEY=0` — send no free key at all.
- `OPENCODE_ANONYMOUS_SOURCE_DB=path` — read the reusable free key from another
  OpenCode database.
- `OPENCODE_ANONYMOUS_BIN=path` — launch a different binary in anonymous mode.
  Point this at `larpcode` to use the hardened fork instead of the downloaded
  OpenCode release.

## Environment

- `OPENCODE_NO_UPDATE=1` — skip the update check.
- `OPENCODE_AUTO_UPDATE=1` — update without asking.
- `OPENCODE_HOME=/path` — where the binary and version file live
  (default `~/.opencode`).
- `OPENCODE_UPDATE_API=url` — override the update API endpoint.
- `OPENCODE_REGISTRY=url` — override the npm registry base URL.
- `OPENCODE_NO_PROGRESS=1` — disable the animated download bar.
- `NO_COLOR=1` — disable colors while keeping the progress bar.

The manager sets `OPENCODE_DISABLE_AUTOUPDATE=1` for the child process so
OpenCode's built-in updater does not conflict with it.

## Notes

- The binary lives outside the Nix store, so it is not reproducible and Nix
  cannot roll it back. Nix rebuilds only change the manager, not OpenCode.
- The flake does not need to be updated for new OpenCode releases.
- The old `update.sh` script and the nightly self-update timer are obsolete;
  remove the timer if it is still installed.
- To uninstall, remove `opencode-manager` from `systemPackages` or the profile,
  then delete the managed install: `rm -rf ~/.opencode`.
