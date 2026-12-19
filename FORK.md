# Vimeflow terminal fork

This repository is an Apache-2.0 tracking fork of
[`herdrdev/herdr`](https://github.com/herdrdev/herdr). It preserves Herdr's
license and notices while carrying the native Vimeflow terminal work on a
separate product branch.

## Fork base

- Upstream repository: `https://github.com/herdrdev/herdr`
- Fork repository: `https://github.com/winoooops/vimeflow-terminal`
- Base tag: `v0.8.0`
- Base commit: `346411fa21afd297f5ed3b3fa56f9e3fbf7654b7`
- Bootstrap date: 2026-08-18

## Branch model

- `master` is a pristine, fast-forward-only mirror of `upstream/master`. Never
  commit fork changes there.
- `main` is the default product branch. It began at `v0.8.0` and carries all
  Vimeflow changes.
- Upstream releases are merged into `main` through review branches and pull
  requests, once per release rather than once per upstream commit.
- Fork feature work follows the same rule (since 2026-08-27): no direct
  pushes to `main` — every change lands through a reviewed GitHub PR tied to
  a tracked issue; fork CI gates the PR.
- `dev` is the integration branch (since 2026-12-11). Feature restores and
  upstream release merges land on `dev` through reviewed PRs, with green fork
  CI, and `dev` is promoted to `main` once it is stable. Fork CI runs for both
  branches.

`origin` points to the fork and `upstream` points to `herdrdev/herdr`.

## 2026-12 rollback: squashed upstream merges dropped fork features

The upstream merges for herdr v0.9.0 (#22, `28b6bf33`) and v0.9.5 (#23,
`cbe02944`) were squash-merged, and their conflict resolution kept upstream's
side for most fork-owned code. The tab island, Agents sidebar cards, trace
navigation, compact-rail agent marks and part of title sync were removed from
`main` as a result. The earlier v0.8.2 merge (#21, `107ca3e6`) had already
landed with red fork CI and broke tests, although it kept the fork features.

On the `dev` integration branch, the tree was restored to `b811085a` (#20), the last state with all Vimeflow
features and passing fork CI tests. That puts the upstream base back at herdr
v0.8.0. The later fork commits (#24, #25, #26 and the release CI fixes) were
replayed on top, and the result was committed forward without rewriting
history. `main` was left unchanged until `dev` is promoted. The release workflow's Zig pin follows the vendored libghostty-vt
(0.15.2).

The v0.8.2, v0.9.0 and v0.9.5 upstream merges will be redone as reviewed PRs
that port each fork feature onto upstream's restructured modules. Upstream
merges must use a real merge commit (not a squash), so that `git merge-base`
keeps tracking the upstream release that was merged, and they must not land
with red fork CI.

### v0.9 port (2026-12)

The v0.8.2 merge landed on `dev` in #30. GitHub squashed it, so `port/v0.9`
starts with an `ours` merge of `v0.8.2` that records the ancestry without
changing content.

Herdr v0.9.0 replaced the server-side UI and input modules (`src/app/input/`,
`src/ui/tabs.rs`, `src/ui/menus.rs`, `src/ui/navigator.rs`) with a
client-side shell under `src/client/shell/`. The fork features built on the
old modules cannot be merged and are rebuilt instead, on the staging branch
`port/v0.9`:

1. Merge `v0.9.5` into `port/v0.9` (this also covers v0.9.0). The tree starts
   from `main` at `cd1f4c5b`, which is v0.9.5 with the fork's naming, hook,
   watcher and update changes and passed fork CI. Stale v0.9.0 files that
   v0.9.5 deleted are dropped. The fork feature sources that `main` carries
   (`src/title_sync/`, `src/agent_cards*`, `src/input/trace.rs`,
   `src/app/title_sync.rs`, `src/app/pane_label.rs`,
   `src/server/headless/embedded_watcher.rs`) stay in the tree but are not
   registered in the module tree, so they are not compiled until ported.
2. Port one feature per PR into `port/v0.9`: title sync, Agents sidebar cards,
   compact-rail agent marks and numbers, trace navigation, and the tab island.
3. Merge `port/v0.9` into `dev` with a merge commit once every feature is back
   and fork CI is green.

Agent cards on v0.9: the server still reads the watcher's state stream
(`src/agent_cards/telemetry.rs`), but the cards are drawn by the client shell.
Each snapshot agent carries an optional `telemetry` field holding the watcher's
`PaneTelemetry` as JSON. The field is skipped when empty, so endpoints and
clients without it keep exchanging the upstream shape. The multi-machine
aggregate agent list and the mobile layout keep upstream's token rows.

Trace navigation on v0.9 (`src/client/shell/agent_nav.rs`) is client state
only and never reaches the server. `keys.focus_agents` (default `prefix+a`)
enters `ClientShellMode::Agents`: `j`/`k` move a card cursor without moving
pane focus, `l` descends into that card's traces, `o`/enter opens the trace
detail panel, `h` climbs one level, enter on a card focuses its pane, and
`esc`/`q` leave. The card renderer exports a hit rect for every selectable
trace row it draws, so a click selects a row and a second click opens it
without re-deriving card geometry. The superseded `src/input/trace.rs` stub
is removed.

The tab island on v0.9 (`src/client/shell/island.rs`) is drawn by the client
shell's tab row: `ui.tab_bar_style = "island"` (the default) dispatches there
from `tabs.rs`, and `"classic"` keeps upstream's labeled strip. Island markers
are pushed as ordinary tab hits, so clicking, right-clicking and dragging a
marker reuse upstream's tab input path. This first slice ports the capsule:
`[ui.island]` `position`, `display`, `caps` and `active_title`. Tab-switch
motion and the notification bell, records and panel follow as separate PRs,
with their config keys.

## Removed paths and upstream merge policy

`REMOVED_PATHS` is the machine-readable deletion registry. Each non-comment
line is either an exact repository-relative path or a directory prefix ending
in `/`. Fork CI compares those entries with `git ls-files`; a registered path
must have no tracked match.

- `master` remains a pristine fast-forward mirror. Registered deletions exist
  only on product branch `main`.
- Before each upstream release merge, fetch tags and review the upstream diff
  for every registered exact path and prefix.
- When upstream modifies a registered removed file, resolve the
  modify/delete conflict in favor of deletion on `main` only after deciding
  whether its behavior must be ported into a retained binary-essential or
  fork-owned path. Record any port as a normal fork modification.
- When upstream adds a file below a registered prefix, the guard fails. Delete
  it when it belongs to the retired surface. If it creates a real binary or
  test dependency, narrow or remove the registry entry in a dedicated
  reviewed PR; never silently force-delete the new dependency.
- Keep-but-exclude paths are not fork-edited. Accept the upstream side during
  merges and keep those paths outside fork workflows, packaging, and
  documented validation.
- A merge that resurrects a registered path must fail fork CI before reaching
  `main`; the guard does not inspect ignore rules or local Git configuration.

The remaining issue #3 tail is intentionally retained: repository-gated
upstream release/preview/Nix automation, `ci.yml`, Nix packaging inputs,
Windows ConPTY packaging consumed by `ci.yml`, and the high-churn website,
release, and `docs/next` sources. Those surfaces wait for fork-owned docs and
release decisions rather than being deleted piecemeal.

### Release-tag merge probe baseline

The Round 2b probe merged `v0.8.2`
(`9eb521456ac0d19d3ab3d9d7cea3cca10baa8a4c`) with
`--no-commit --no-ff` into cleanup commit `cf7d3c5b`, then aborted the merge
and removed the temporary worktree and branch.

The expected baseline is 11 content conflicts:

```text
AGENTS.md
Cargo.lock
README.md
docs/next/website/src/data/config-reference.json
justfile
src/app/mod.rs
src/app/state.rs
src/config/io.rs
src/config/model.rs
src/server/headless.rs
src/ui/sidebar.rs
```

There are 117 expected `deleted in main, modified in v0.8.2` conflicts:

| Registered set | Conflicts |
| --- | ---: |
| `.githooks/pre-commit` | 1 |
| `.github/workflows/website.yml` | 1 |
| `SPONSORS.md` | 1 |
| `docs/preview/` | 49 |
| `docs/versions/` | 61 |
| `workers/plugin-marketplace/` | 4 |

The retained, fork-modified `.github/workflows/issue-gate.yml` has one inverse
`deleted in v0.8.2, modified in main` conflict. Four paths merge as clean
upstream additions below registered prefixes and must then be rejected by the
reappearance guard: `website/assets/og-blog-yc-v1.png`,
`website/assets/where-do-agents-run-while-you-sleep.png`,
`website/assets/yc-logo.svg`, and `workers/plugin-marketplace/bun.lock`.

## Baseline

Rechecked on macOS arm64 with Rust/Cargo 1.96.1 on 2026-08-18:

| Command | Exit | Result |
| --- | ---: | --- |
| `cargo build --locked` with a cold Zig dependency cache | 101 | Zig 0.15.2 still received HTTP `400 Bad Request` for the themes tarball even though `curl` fetched the same URL with HTTP 200. This is local Zig-fetch behavior, not a dead artifact. |
| `cargo build --locked` after pre-seeding that tarball into Zig's package cache | 0 | Herdr built successfully. The fork did not modify the vendored dependency or build script. |
| Focused stock-announcement regression test | 0 | 1 passed, 0 failed. Stock manifest announcements remain disabled; the existing local-preview test remains intact. |
| Focused graphics cancellation test, 20 isolated runs | 0 | 20 passed, 0 failed. See the upstream baseline flake below. |
| `cargo test --locked` | 101 | 2936 passed, 2 failed: the untouched upstream graphics race and the raw-harness workspace-ID counter test described below. The announcement regression and all collateral `PoisonError` failures are gone. |

The cold-cache HTTP failure reproduces from the unmodified `v0.8.0` base. The
vendored dependency was not changed. CI fetches the artifact successfully on
both operating systems; macOS CI uses upstream's patched Homebrew Zig setup.

For a cold local Zig cache, run `scripts/preseed_zig_cache.sh` before
`cargo build --locked`. The script downloads the themes tarball and other
archives that Zig 0.15.2 fails to fetch locally, imports them into Zig's global
package cache, and rejects content hashes that no longer match the vendored
`build.zig.zon` manifests.

Upstream already shipped a macOS/Linux CI matrix, but its push trigger omitted
the fork's `main` branch. `.github/workflows/fork-ci.yml` supplies the requested
`cargo build --locked` plus the upstream `cargo nextest` test harness for pushes
and pull requests targeting `main` without modifying the upstream workflow.

Local Rust tests follow upstream CI: use `cargo nextest run --locked` on Linux
and `cargo nextest run --locked -E 'not binary(live_handoff)'` on macOS, where
upstream CI excludes that platform-sensitive integration binary. Raw
`cargo test` is not the project baseline because its shared-process harness
triggers the two known upstream failures below.

The inherited Nix workflow is disabled in this fork. Its nixpkgs
`importCargoLock` path downloads crates through `crates.io/api`, whose GitHub
runner requests currently fail with HTTP 403 because the fixed-output fetcher
does not expose a per-crate user-agent override. Local `nix build` remains the
packaging validation path and was validated with the watcher dependency's
registered `cargoLock.outputHashes` entry.

### Upstream baseline test behavior

- `api::server::pane_graphics_stream::tests::inactive_owner_cancels_idle_stream_and_dispatches_close`
  is order/timing dependent on slow raw-`cargo test` runners. At v0.8.0 the
  server writes the open acknowledgement before registering the stream, so the
  test thread can request cancellation before registration and then time out.
  Fork CI runs it under upstream's isolated nextest harness and retries exactly
  this test up to two times via `.config/nextest.toml`; fork code does not patch
  the graphics implementation or test. Two consecutive CI runs demonstrated
  that process isolation reduced but did not eliminate the race.
- `workspace::tests::generated_workspace_ids_are_short_base32_handles` assumes
  a fresh global workspace-ID counter. Raw `cargo test` shares that counter
  across the 2938-test unit-test process and can exceed the asserted two-digit
  range before this test runs. Upstream CI uses nextest's per-test processes,
  which preserve the test's intended isolation; fork CI now does the same.

## Upstream-edit registry

Apache-2.0 section 4(b) changes to upstream source files carry this notice at
the top of the file:

```rust
// Modified from herdr by the vimeflow project — see FORK.md
```

| Upstream path | Reason | Fork commit |
| --- | --- | --- |
| `src/remote/unix.rs` | Discover and install remote binaries under Vimeflow names, validating the staged fork version and protocol before replacement. | PR #17 blocking fixes |
| `src/update.rs` | Prevent hosted Herdr manifest fetches, self-update installs, and background update checks in the fork. | `faf956e9b815045ca114d89b7faf9534386e0e8b` |
| `src/cli.rs` | Reject fork-disabled update channels, dispatch the native watcher CLI, and share its coexistence diagnostics with server startup. | `dded4c73`, `b3aff323` |
| `src/product_announcements.rs` | Ignore announcements delivered through stock Herdr update manifests while retaining local preview support and its intentionally dormant helpers. | `faf956e9b815045ca114d89b7faf9534386e0e8b`, P5 clippy gate (this commit) |
| `src/app/mod.rs` | Align stock-manifest and legacy-row tests, register native title sync (+ the ungated pane_label module so Windows keeps the rename API), apply live Agents-card, compact-rail, and tab-island settings, initialize island view and notification state, route headless island-panel text/paste interception, reconcile Agents navigation and detail visibility from foreground geometry, orchestrate input-source-safe panel closure, preserve island toast lifetimes, and initialize watcher telemetry. | `e312ccf8`, `e006a1ea`, `b8a6406c`, `95a7db2a`, P5 gate fix, compact-rail numbers, PR #6, compact-rail agent marks (this commit), dynamic island capsule (this commit), island motion (this commit), island notifications (this commit), island notification arrivals (this commit), island notification bell (this commit), island notification panel (this commit), emoji island bell (this commit), island notification review fixes (this commit), island panel geometry reconciliation (this commit), island notification marvin fixes (this commit), island notification popup exclusion (this commit), island notification single-client follow-up (this commit) |
| `src/app/actions.rs` | Trigger coalesced title recomputation, reset focused-card collapse state on pane focus changes, refresh island hit geometry after tab mutations, and produce, maintain, activate, and expire island notification records and their single arrival toasts with popup mutual exclusion. | `e006a1ea`, `158aabf9`, dynamic island capsule (this commit), island motion (this commit), island active title (this commit), island notifications (this commit), island notification arrivals (this commit), island notification bell (this commit), island notification panel (this commit), island notification review fixes (this commit), island notification marvin fixes (this commit), island notification popup exclusion (this commit), island notification single-client follow-up (this commit) |
| `src/app/api.rs` | Initialize island record activation metadata on API-created notification toasts and refresh island-owned arrival contexts from live runtimes. | island notification arrivals (this commit), island notification single-client follow-up (this commit) |
| `src/app/input/mod.rs` | Intercept trace detail mouse events before pane focus and URL handlers. Prioritize island-panel key dispatch before pane input, preserve prefix-binding semantics while it is open, consume text and paste, and keep its command keys ASCII-capable. | island notification panel (this commit), island notification review fixes (this commit), island notification marvin fixes (this commit), island notification single-client follow-up (this commit), PR #17 blocking fixes |
| `src/app/input/navigate.rs` | Keep indexed and relative Agent focus aligned with the cards-visible order, initialize island record activation metadata on navigation toasts, and dispatch the island-panel keybind. | `158aabf9`, island notification arrivals (this commit), island notification panel (this commit), island notification review fixes (this commit) |
| `src/app/input/mouse.rs` | Consume trace detail mouse events and scroll the panel body. Focus Agent cards, toggle the focused card from its chevron zone, route island marker, bell, panel, and context-menu clicks, keep tab reordering classic-only, and activate ordinary and island-owned toasts. | `158aabf9`, dynamic island capsule (this commit), empty island labels (this commit), island notification arrivals (this commit), island notification bell (this commit), island notification panel (this commit), first-class island bell (this commit), island notification review fixes (this commit), island notification reconciliation (this commit), PR #17 blocking fixes |
| `src/app/input/sidebar.rs` | Use card-aware body geometry for Agent hit testing and keep classic tab-drag tests on the classic renderer. | `158aabf9`, P5 gate fix (this commit), dynamic island capsule (this commit) |
| `src/app/input/modal.rs` | Snap the island animation when a TUI rename changes rendered title geometry and handle island-panel menu keys. | island motion (this commit), island active title (this commit), island notification panel (this commit) |
| `.github/workflows/ci.yml` | Point the Windows ConPTY smoke and packaging steps at the renamed build output. The bundle's internal `herdr.exe` name is upstream's and left alone. | vimeflow rename (this commit) |
| `.github/workflows/preview.yml` | Same, for the preview packaging step. | vimeflow rename (this commit) |
| `scripts/windows_check.ps1` | Lint and test the renamed bin target. | vimeflow rename (this commit) |
| `src/cli/server_not_running.rs` | Name the renamed executable in the socket-override branch of the start hint. | vimeflow rename (this commit) |
| `src/ui/menus.rs` | Render the agent-card trace mode bar and the watcher-backed trace detail panel with a single frame and space for its body. | agent card trace navigation (this commit), PR #17 blocking fixes |
| `src/app/input/terminal.rs` | Initialize island record activation metadata on terminal-input toast fixtures and intercept island-panel keys before pane forwarding. | island notification arrivals (this commit), island notification panel (this commit), island notification review fixes (this commit) |
| `src/app/api/layouts.rs` | Clear island animation before applying API-driven layout replacements. | island motion (this commit) |
| `src/app/api/panes.rs` | Route pane-label API mutations through the shared title ownership and event helper, clear island animation on API pane moves, and retarget island records after pane moves. | `e006a1ea`, island motion (this commit), island notification review fixes (this commit) |
| `src/app/api/plugins/mod.rs` | Cover the plugin-tab island-animation clear with a regression test, and route the agent watcher's `open-sidebar` action to the native agents sidebar the fork renders in its place. | island motion (this commit), agent card trace navigation (this commit) |
| `src/app/api/plugins/panes.rs` | Clear island animation when a plugin-created tab lands in the active workspace. | island motion (this commit) |
| `src/app/api/tabs.rs` | Keep classic tab-bar reflow coverage and snap island motion when API renames change rendered title geometry. | dynamic island capsule (this commit), island motion (this commit), island active title (this commit) |
| `src/app/state.rs` | Keep Agents commands in the ASCII input-source realm. Track title-sync generations, live Agents-card, compact-rail, tab-island presentation and notification state, toast activation and delayed-delivery metadata, hit geometry, and non-blocking watcher telemetry snapshots. | `e006a1ea`, `b8a6406c`, `95a7db2a`, compact-rail numbers, compact-rail agent marks (this commit), dynamic island capsule (this commit), island motion (this commit), island notifications (this commit), island notification arrivals (this commit), island notification bell (this commit), island notification panel (this commit), island notification single-client follow-up (this commit) |
| `src/app/runtime.rs` | Tick island springs, include their deadline in the monolithic run-loop scheduler, and repaint/capture panel mouse input. | island motion (this commit), island notification panel (this commit), island panel geometry reconciliation (this commit) |
| `src/app/title_sync.rs` | Add `Adopt` handling: when no ownership file exists for a pane, persist the current label as ownership on first poll so subsequent title-sync updates are not permanently locked out. | Windows support, title-sync Adopt fix (this commit) |
| `src/app/popup.rs` | Keep popup panes and the island notification panel mutually exclusive while restoring the host input source on popup open. | island notification popup exclusion (this commit) |
| `README.md` | Replace upstream's product README with fork framing: try-herdr-first redirect, the opinionated-layer scope, shipped/upcoming features (now including the tab island and compact-rail agent marks), build-from-source instructions, tracking-fork model, attribution, and links to the zh-CN and ja translations. Upstream's sponsor block, download/stars badges, demo video, and logo are dropped; a sponsor-herdr credit line is kept. | PR #2, island and rail features (this commit) |
| `README.zh-CN.md` | Replace upstream's Chinese README, which described herdr and embedded the removed logo, with a translation of the fork README so the Chinese entry point describes vimeflow. | fork README translations (this commit) |
| `AGENTS.md` | Fork-only agent guidance: upstream's text is no longer carried. The file points at upstream's `AGENTS.md` and docs, keeps a short digest of the universal rules that still bind, and documents the fork's branch model, naming, commands, and architecture. `CLAUDE.md` remains a symlink to it. | PR #2, fork-only rewrite (this commit) |
| `.github/workflows/issue-gate.yml` | Keep upstream issue-template enforcement from closing or editing issues in the fork. | PR #8 |
| `.github/workflows/release.yml` | Keep upstream release publishing and issue-closing jobs from running in the fork. | PR #8 |
| `.github/workflows/preview.yml` | Keep upstream preview publishing from running in the fork. | PR #8 |
| `.github/workflows/label-next-release-issues.yml` | Keep upstream release-label automation from editing fork issues. | PR #8 |
| `.github/workflows/nix.yml` | Disable the inherited GitHub Nix check in the fork after its fixed-output crate fetches repeatedly failed with crates.io HTTP 403; local `nix build` remains the packaging check. | PR #8 |
| `justfile` | Remove task-runner entry points for retired repository hooks and the plugin-marketplace Worker while preserving fork build, lint, test, and integration-asset recipes. | PR #9 |
| `.gitignore` | Whitelist `docs/vimeflow/` (fork specs/plans) alongside upstream's docs whitelist entries. | `f8229b2e` |
| `docs/next/website/src/content/docs/agents.mdx` | Document the built-in watcher, automatic agent titles, standalone-plugin migration, adaptive Agent cards, compact-rail numbering, and compact-rail agent marks. | `18a6a734`, P5, compact-rail numbers, compact-rail agent marks (this commit) |
| `docs/next/website/src/content/docs/configuration.mdx` | Document the tab island configuration, display modes, foreground-client notification limitation, notification arrivals, bell and panel controls, classic escape hatch, desktop toast placement, and live reload. | dynamic island capsule (this commit), island motion (this commit), island active title (this commit), island notification arrivals (this commit), island notification bell (this commit), island notification panel (this commit), emoji island bell (this commit), island notification single-client follow-up (this commit), island toast placement (this commit) |
| `docs/next/website/src/data/config-reference.json` | Add the native agent watcher, title-sync, Agent-card, compact-rail, and tab-island and toast-position configuration and keybinding keys to the generated user reference snapshot. | `18a6a734`, P5, compact-rail numbers, compact-rail agent marks (this commit), dynamic island capsule (this commit), island motion (this commit), island active title (this commit), island notification arrivals (this commit), island notification bell (this commit), island notification panel (this commit), emoji island bell (this commit), island toast placement (this commit) |
| `Cargo.toml` | Add the `herdr-agent-watcher` runtime dependency (now universal, pinned to `v0.3.2` with Windows support), plus direct SQLite access for OpenCode titles. Skip zig network fetch in `build.rs` when output lib already exists. | `ebff8667`, `4df9fb1a`, `95a7db2a`, watcher v0.2.4 bump, Windows support (this commit) |
| `Cargo.lock` | Lock the watcher tag and direct SQLite reader dependency. | `ebff8667`, `4df9fb1a`, `95a7db2a`, watcher v0.2.4 bump (this commit) |
| `nix/package.nix` | Supply the verified NAR hash for watcher v0.2.8 (49ab194f) and select vimeflow as the main program. | `ebff8667`, `95a7db2a`, watcher v0.2.4 bump (this commit), PR #17 blocking fixes |
| `src/api/schema/tests.rs` | Keep the generated schema canonically ordered when the watcher enables `serde_json/preserve_order`. | `502f2f6b993e62e99ad98b97a71e813a0e258bc3` |
| `src/config/model.rs` | Add startup-only native watcher and title-sync sections plus live tab-island configuration, notification policy, panel keybinding, and island-anchored toast defaults. | `c3c70979`, dynamic island capsule (this commit), island motion (this commit), island active title (this commit), island notification arrivals (this commit), island notification bell (this commit), island notification panel (this commit), emoji island bell (this commit), island toast placement (this commit) |
| `src/config/keybinds.rs` | Parse, validate, and expose the rebindable island-panel toggle action. | island notification panel (this commit) |
| `src/logging.rs` | Point the default tracing filter at the renamed crate root; a bin rename moves every target, and a stale directive silently disables all file logging. | vimeflow rename (this commit) |
| `src/config/io.rs` | Recognize native feature sections and diagnose legacy Agents-row settings and invalid compact-rail and island bell mark overrides from raw startup/live TOML; own the fork's isolated app directory names. | `c3c70979`, `b8a6406c`, compact-rail agent marks (this commit), island notification bell (this commit), vimeflow rename (this commit) |
| `src/config.rs` | Export the fork's Agents-card view, compact-rail leading, and tab-island configuration types. | `b8a6406c`, compact-rail agent marks (this commit), dynamic island capsule (this commit), island motion (this commit), island notification arrivals (this commit) |
| `src/config/sidebar.rs` | Add live Agents-card, idle-filter, and compact-rail number and agent-mark settings beside legacy row configuration. | `b8a6406c`, compact-rail numbers, compact-rail agent marks (this commit) |
| `src/server/headless.rs` | Own the embedded watcher, telemetry ingestion, and title-sync lifecycles across normal and handoff server paths, reconcile shared island-panel and Agents navigation state from foreground-client geometry, own foreground input-source switching, keep island arrivals out of stock notification delivery, reject retained PTY patching under the panel, warn about enabled standalone twins, and keep test construction cfg-clean on Windows. | `dd08df50`, `e006a1ea`, `b3aff323`, `95a7db2a`, PR #6, island motion (this commit), island notification arrivals (this commit), island panel geometry reconciliation (this commit), island notification review fixes (this commit), island notification single-client follow-up (this commit) |
| `src/cli/spec.rs` | Describe the native watcher command group and its supported subcommands, and name the program `vimeflow` in generated usage. | `dded4c73`, vimeflow rename (this commit) |
| `src/main.rs` | Register the native title-sync and Agent-card modules (now universal, ungated from Unix-only). | `f4af78b5`, `95a7db2a`, Windows support (this commit) |
| `src/events.rs` | Return blocking title-reader results to the server thread for identity-checked application. | `e006a1ea` |
| `src/ui.rs` | Export shared Agent-card geometry to sidebar input handling, keep selected cards visible after geometry or telemetry changes, and compute tab-island row, panel, hit geometry, and notification-driven one-tab visibility, with shared desktop toast render and hit geometry. | `158aabf9`, dynamic island capsule (this commit), island motion (this commit), island notification arrivals (this commit), island notification panel (this commit), island notification review fixes (this commit), island panel geometry reconciliation (this commit), island notification marvin fixes (this commit), island toast placement (this commit), PR #17 final review |
| `src/ui/keybind_help.rs` | Show the island notification panel action in keybinding help. | island notification panel (this commit) |
| `src/ui/tab_surface.rs` | Characterize the island-default full-app frame while retaining the classic frame baseline. | dynamic island capsule (this commit), stable island capsule (this commit) |
| `src/ui/tabs.rs` | Dispatch tab-bar rendering and geometry between the classic bar and the fork-added island, including capsule and interaction hit areas. | dynamic island capsule (this commit), island active title (this commit), stable island capsule (this commit), island notification panel (this commit) |
| `src/ui/sidebar.rs` | Delegate Agents content to adaptive cards, render the compact rail with configurable leading slots and centered dot-only rows, and keep shared geometry cfg-clean on Windows. | `158aabf9`, `53970ca3`, P5 clippy gate, compact-rail numbers, centered rail dots, PR #6, compact-rail agent marks (this commit) |
| `src/ui/status.rs` | Anchor desktop toasts to the island, preserve corner placement, and initialize island record activation metadata on status-toast fixtures. | island notification arrivals (this commit), island toast placement (this commit) |
| `flake.nix` | Launch the renamed vimeflow executable from the Nix app. | PR #17 blocking fixes |
| `skills/herdr/SKILL.md` | Teach bundled callers to use vimeflow while retaining HERDR_* session routing. | PR #17 blocking fixes |
| `src/cli/completion.rs` | Register generated shell completions for the vimeflow executable. | PR #17 blocking fixes |
| `src/integration/assets/antigravity_cli/herdr-agent-state.ps1` | Call vimeflow and bump the paired integration version once from v0.8.0, retaining HERDR_* routing. | PR #17 blocking fixes |
| `src/integration/assets/antigravity_cli/herdr-agent-state.sh` | Align the Unix hook marker with its Windows counterpart’s fork CLI migration version. | PR #17 blocking fixes |
| `src/integration/assets/claude/herdr-agent-state.ps1` | Call vimeflow and bump the paired integration version once from v0.8.0, retaining HERDR_* routing. | PR #17 blocking fixes |
| `src/integration/assets/claude/herdr-agent-state.sh` | Align the Unix hook marker with its Windows counterpart’s fork CLI migration version. | PR #17 blocking fixes |
| `src/integration/assets/codex/herdr-agent-state.ps1` | Call vimeflow and bump the paired integration version once from v0.8.0, retaining HERDR_* routing. | PR #17 blocking fixes |
| `src/integration/assets/codex/herdr-agent-state.sh` | Align the Unix hook marker with its Windows counterpart’s fork CLI migration version. | PR #17 blocking fixes |
| `src/integration/assets/copilot/herdr-agent-state.ps1` | Call vimeflow and bump the paired integration version once from v0.8.0, retaining HERDR_* routing. | PR #17 blocking fixes |
| `src/integration/assets/copilot/herdr-agent-state.sh` | Align the Unix hook marker with its Windows counterpart’s fork CLI migration version. | PR #17 blocking fixes |
| `src/integration/assets/droid/herdr-agent-state.ps1` | Call vimeflow and bump the paired integration version once from v0.8.0, retaining HERDR_* routing. | PR #17 blocking fixes |
| `src/integration/assets/droid/herdr-agent-state.sh` | Align the Unix hook marker with its Windows counterpart’s fork CLI migration version. | PR #17 blocking fixes |
| `src/integration/assets/kimi/herdr-agent-state.ps1` | Call vimeflow and bump the paired integration version once from v0.8.0, retaining HERDR_* routing. | PR #17 blocking fixes |
| `src/integration/assets/kimi/herdr-agent-state.sh` | Align the Unix hook marker with its Windows counterpart’s fork CLI migration version. | PR #17 blocking fixes |
| `src/integration/assets/qodercli/herdr-agent-state.ps1` | Call vimeflow and bump the paired integration version once from v0.8.0, retaining HERDR_* routing. | PR #17 blocking fixes |
| `src/integration/assets/qodercli/herdr-agent-state.sh` | Call vimeflow and bump the paired integration version once from v0.8.0, retaining HERDR_* routing. | PR #17 blocking fixes |
| `src/integration/mod.rs` | Migrate the fork CLI hooks once from the integration versions released in v0.8.0. | PR #17 blocking fixes |
| `src/integration/tests.rs` | Keep outdated integration status expectations aligned with the migration constants. | PR #17 blocking fixes |
| `tests/cli/hooks.rs` | Verify the QoderCLI hook calls vimeflow with inherited session routing even beside upstream herdr. | PR #17 blocking fixes |
| `tests/cli/surface.rs` | Verify both completion generators register vimeflow without starting a session. | PR #17 blocking fixes |

| `src/cli/agent.rs` | Name vimeflow in agent command usage and diagnostics. | PR #17 blocking fixes |
| `src/cli/api.rs` | Name vimeflow in api command usage and diagnostics. | PR #17 blocking fixes |
| `src/cli/integration.rs` | Name vimeflow in integration command usage and diagnostics. | PR #17 blocking fixes |
| `src/cli/notification.rs` | Name vimeflow in notification command usage and diagnostics. | PR #17 blocking fixes |
| `src/cli/pane.rs` | Name vimeflow in pane command usage and diagnostics. | PR #17 blocking fixes |
| `src/cli/plugin.rs` | Name vimeflow in plugin command usage and diagnostics. | PR #17 blocking fixes |
| `src/cli/server.rs` | Name vimeflow in server command usage and diagnostics. | PR #17 blocking fixes |
| `src/cli/tab.rs` | Name vimeflow in tab command usage and diagnostics. | PR #17 blocking fixes |
| `src/cli/workspace.rs` | Name vimeflow in workspace command usage and diagnostics. | PR #17 blocking fixes |
| `src/cli/worktree.rs` | Name vimeflow in worktree command usage and diagnostics. | PR #17 blocking fixes |
| `src/client/mod.rs` | Name vimeflow in server-start and reattach guidance and matching tests. | PR #17 blocking fixes |
| `src/server/autodetect.rs` | Name vimeflow in launch documentation, startup diagnostics, and restart guidance tests. | PR #17 blocking fixes |
| `src/session.rs` | Build vimeflow session attach/stop commands and align usage and restart guidance tests. | PR #17 blocking fixes |
| `src/title_sync/orchestration.rs` | Add Claude spinner characters (◐◑◒◓) to the terminal-title decorator strip list so fallback titles are clean. | title-sync spinner fix (this commit) |
| `src/title_sync/policy.rs` | Add `Adopt` variant to `RenameDecision`: when no ownership file exists (`previous=None`) and a label is present, adopt it rather than treating it as a manual rename. Prevents permanent title-sync lock-out after server restart restores session state. | title-sync Adopt fix (this commit) |
| `src/ui/release_notes.rs` | Name the fork executable in update guidance and matching rendering tests. | PR #17 blocking fixes |
| `tests/api_ping.rs` | Run the renamed vimeflow binary and use its configuration and session directories in integration tests. | PR #17 blocking fixes |
| `tests/auto_detect.rs` | Run the renamed vimeflow binary and use its configuration and session directories in integration tests. | PR #17 blocking fixes |
| `tests/client_mode.rs` | Run the renamed vimeflow binary and use its configuration and session directories in integration tests. | PR #17 blocking fixes |
| `tests/cross_area.rs` | Run the renamed vimeflow binary and use its configuration and session directories in integration tests. | PR #17 blocking fixes |
| `tests/detach_reattach.rs` | Run the renamed vimeflow binary and use its configuration and session directories in integration tests. | PR #17 blocking fixes |
| `tests/live_handoff.rs` | Run the renamed vimeflow binary and use its configuration and session directories in integration tests. | PR #17 blocking fixes |
| `tests/multi_client.rs` | Run the renamed vimeflow binary and use its configuration and session directories in integration tests. | PR #17 blocking fixes |
| `tests/server_headless.rs` | Run the renamed vimeflow binary and use its configuration and session directories in integration tests. | PR #17 blocking fixes |
| `tests/cli/agents.rs` | Invoke the renamed vimeflow binary in agent CLI test commands. | PR #17 blocking fixes |
| `tests/cli/harness.rs` | Launch vimeflow and locate its configuration, session, and plugin directories in the CLI harness. | PR #17 blocking fixes |
| `tests/cli/plugins.rs` | Use the vimeflow-dev directory in plugin CLI tests. | PR #17 blocking fixes |
| `tests/cli/sessions.rs` | Invoke vimeflow and expect the renamed session attach and startup hints. | PR #17 blocking fixes |
| `tests/cli/workspace.rs` | Expect vimeflow in configuration-check usage output. | PR #17 blocking fixes |
| `tests/support/mod.rs` | Identify test servers by the renamed vimeflow binary path on Linux. | PR #17 blocking fixes |

Non-commentable modified files must also be listed in `MODIFICATIONS` beside
`LICENSE`.

## Upstream merge procedure

For each upstream release:

1. Fetch `upstream` and tags, then fast-forward local `master` to
   `upstream/master` and push that mirror to `origin/master`.
2. Create `sync/vX.Y.Z` from `main` and merge the signed or verified upstream
   release tag into it with a merge commit.
3. Compare changed upstream paths with the registry above. Resolve conflicts
   and registered deletions explicitly, retain the in-file notice on every
   fork-modified upstream source file, and update both registries and
   `MODIFICATIONS` in the same PR. `AGENTS.md` carries no upstream text: take
   `main`'s side and fold any change to upstream's universal rules into its
   digest.
4. Run the macOS/Linux build-and-test matrix and review the complete diff.
5. Merge the sync PR into `main`; never auto-resolve conflicts or commit fork
   work directly to `master`.

## Branding rename surface

### Renamed

- The executable is `vimeflow` (`[[bin]]` in `Cargo.toml`). The Cargo *package*
  is still `herdr`, so `herdr::` paths in `tests/` and the registry above keep
  resolving.
- `config::io::app_dir_name()` is `vimeflow` / `vimeflow-dev`, which moves the
  config dir, state dir, sessions, sockets and plugin state together.
- User-facing command strings: clap's program name, `--help` usage, the
  `session::local_attach_command` / `stop_command_for` builders, and the "run
  `…`" hints in error messages.

Vimeflow starts with a clean configuration in its own directory.

Two consequences worth remembering, both found by tests rather than review:

- **Tracing targets follow the bin name, not the package name.** Renaming the
  executable moved every target from `herdr::…` to `vimeflow::…`, so the
  default filter in `src/logging.rs` had to change with it. A stale directive
  there matches nothing and silently disables all file logging.
- **The directory name is three bytes longer**, and macOS caps a Unix socket
  path at 104 bytes. Anything that builds a socket path under the app dir now
  has three bytes less headroom; `tests/watcher_cli.rs` had to shorten its
  temporary root to stay under the limit.

### Deliberately not renamed

`HERDR_*` environment variables and the `herdr.sock` / `herdr-client.sock`
filenames are the integration protocol. `herdr-agent-watcher` alone reads nine
of those variables and is pinned to a released tag, so renaming them breaks
plugins for no user-visible gain. `HERDR_LOG` keeps its name; only the
directive value inside it names the crate.

A later pass would still need to cover release asset, installer and
package-manager names, remaining user-facing "Herdr" prose, icons and logos,
and a compatibility alias period if the environment protocol is ever renamed.

## M0b boundary note

`src/remote/unix.rs` also references Herdr-hosted manifests to provision a
matching binary on a remote host. It does not update the local fork; M0b
scoped neutralization to `src/update.rs`, channel machinery, and product
announcements. PR #17 uses Vimeflow discovery names and installs to
`~/.local/bin/vimeflow`, leaving upstream binaries intact. Every provisioning
source, including hosted assets, must report the matching Vimeflow banner and
protocol on the remote host before it can replace the installed fork binary.
Incompatible sources fail with a diagnostic directing users to
`HERDR_REMOTE_BINARY`; no fork-hosted release system is provided.
