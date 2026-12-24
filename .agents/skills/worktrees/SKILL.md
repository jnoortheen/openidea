---
name: worktrees
description: Run and manage parallel OpenIDEA git worktrees side by side — worktree creation, dev launcher isolation, dynamic MCP bridge ports, separate Cargo target dirs, and cleanup. Use when creating, launching, debugging, or removing a git worktree.
---

# Parallel worktrees

Several worktrees can be developed and run side by side.

- Create one per task: `git worktree add ../<name> -b <branch> origin/main`, then
  `pnpm install` in it.
- Launch with `pnpm tauri dev` / `pnpm dev:app`, not the raw `pnpm exec tauri dev` CLI. The
  wrapper starts Vite on a worktree-derived port (advancing if occupied), passes its actual
  URL to Tauri, and reports an existing launcher instead of starting another for the same
  worktree. HMR uses the Vite port.
- Debug app identity, data, settings, logs and single-instance scope follow the canonical
  worktree path captured at build time, independent of launch cwd. Launching the same debug
  binary again focuses its existing instance and forwards its path argument. Different
  worktrees and the installed release can coexist. `--release` uses normal release identity
  and bypasses the development wrapper.
- MCP bridge ports are dynamic (9223–9322). Use `pnpm dev:status`, connect to the reported
  port, verify identifier/cwd, and pass `appIdentifier: <port>` explicitly. Do not assume the
  default MCP session belongs to this worktree.
- Keep each worktree's Cargo output directory separate; do not point `CARGO_TARGET_DIR` or
  `target` symlinks at a shared directory.
- Each worktree's first build is cold (several minutes) and `cargo build` output takes
  around 9 GB; tests, clippy and incremental builds add more. Avoid running several heavy builds
  on one machine at the same time.
- Stop only processes started for the current worktree/session. Never use broad
  process-name kills such as `pkill openidea`.
- When done: stop that worktree's app and dev session, delete its build output, then
  `git worktree remove ../<name>`.
