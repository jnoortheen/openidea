---
name: workflows
description: Specialized OpenIDEA commands for dogfood builds, language smoke tests, run/debug smoke tests, Java evals, performance benchmarks, and releases. Use when running dogfood builds, smoke tests, evals, perf benchmarks, or preparing a release.
---

# Specialized workflows

Optional toolchain setup: `mise install` (`mise tasks` lists aliases). See `docs/en/contribute/setup.mdx`.

## Dogfood builds

- `pnpm dogfood:local [--build-only]` — build and locally install the grey-icon dogfood desktop
  app sharing release settings and data.
- `pnpm dogfood:remote <remote_name> [--restart | --no-restart] [--clean]` — sync backend sources
  to a host from **Tools › SSH Configurations**, build `openidea-server`, and stage it for Remote
  Development.
- `pnpm dogfood:servers [all | x86_64 | aarch64]` — cross-build and locally stage Linux
  `openidea-server` binaries with Zig.
- `pnpm dogfood:all [all | x86_64 | aarch64] [--build-only]` — run `dogfood:local` and
  `dogfood:servers` in parallel; pass `<remote_name> [--restart | --no-restart]` to run
  `dogfood:local` and `dogfood:remote` instead.

## Smoke tests

- `cargo test -p ide-host --test language_smoke -- --ignored --exact <language>` — code
  intelligence on `fixtures/` with that language's real server installed (pinned versions in
  `.github/tool-versions.env`).
- `pnpm smoke smoke/run.test.ts -t <language>` — run/test that language's fixture through the
  run store and a real `openidea-server` (`cargo build -p ide-host --bin openidea-server` first).
- `pnpm smoke smoke/debug.test.ts -t <language>` — debug that fixture's entry point with the
  installed debugger (on macOS, CodeLLDB and Delve may need `sudo DevToolsSecurity -enable`).

## Perf, evals & releases

- `pnpm perf` (UI interaction latency / frames / leaks) and `pnpm perf:rust` (criterion benches
  vs `perf/budgets.json`).
- `pnpm eval [--only <id>] [--runs n] [--save-baseline]` — Java code intelligence against a
  release `openidea-server` and jdtls (`target/eval/report.json`). Goldens
  (`evals/<language>/golden/`) and `evals/budgets.json` are changed by people only.
- `pnpm release:prepare <version>` — updates app version everywhere, `Cargo.lock`, and the
  plugin API snapshot when `wit/` moved to a new version.
