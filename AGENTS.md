# Desktop Template Instructions

This policy applies to this repository and to projects created from this template.
Keep these instructions aligned with the README, hooks, build configuration and CI.

## Vocabulary

In every reply, teach the user the standard terminology and domain-specific
vocabulary relevant to the task. When the user describes something informally,
give its accepted name so they can look it up and discuss it. At first use,
expand abbreviations and explain each term in plain language using the current
work as context. Distinguish project-specific names from widely used terms.

## Working Policy

Read `README.md`, the relevant source, build configuration, hooks and CI before
editing. Inspect the branch and worktree; preserve unrelated user changes and
keep the work focused on the requested outcome. Finish implementation,
verification and documentation together.

Prefer small, clear changes that fit the existing design. Keep entry points thin,
put reusable behavior in testable modules, and refactor excessive complexity
instead of suppressing checks. Do not weaken warnings, type checks, safety rules,
coverage thresholds or tests to make a change pass. Review every autofix,
especially fixes that can change behavior.

Use the latest stable compatible languages, runtimes, tools and dependencies when
selecting or upgrading them. Verify choices against current primary sources and
document compatibility constraints. Respect the existing pinned environment for
routine work; keep dependency upgrades intentional and include the relevant lock
files. Clarify consequential library choices or missing constraints with the user
before adopting them.

Usually prefer lower-level APIs, or ones low-level enough for the task: they tend to
be more powerful and flexible. At the start of each project, ask the user which level
of abstraction they want.

## Desktop Rules

- Behavior, rules and user-visible text that platforms share belong in `src/`. The core
  is told what happened and when; it reads no clock and calls no system API. Native
  folders translate events and draw. Keep `bridge/` free of behavior.
- When shared behavior changes, update every supported platform in the same change.
- Test on the platform you can run, and check Windows code elsewhere with
  `cargo clippy -p app-windows --all-targets --target x86_64-pc-windows-msvc -- -D warnings`.
  Say which platforms only CI has tested. Do not call a platform done before its CI job passes.
- Native tests must use the private identifiers and folders they already use. Never
  signal, replace or update a real installed app from a test.
- Treat names, identifiers, signature namespaces, asset names and `release/signers` as
  a contract with installed apps. Ask the user before changing them after a release.
- Never create, move or print the private signing key unasked, and never commit one.
  The user runs `release/new-key` and keeps the backup.
- Keep `unsafe` in `windows/` inside modules that already allow it, with a `SAFETY` comment.

## Application Security Policy

Design applications and CLIs to give up unnecessary permissions by default.
Review which files, network connections, devices and subprocesses each feature
and dependency needs. Keep restrictions easy to extend, change or remove.
Apply them inside the executable as early as practical, before starting workers.
Importing a library must never restrict its caller.

For native Linux applications, enable Landlock by default and keep seccomp
opt-in. Prefer the project's language, direct Landlock syscalls and libseccomp
for filters. In Rust, use the Landlock maintainers' safe crate and check its ABI
support. Keep working protections if a layer is unavailable. Report status only
through opt-in diagnostics. Test allowed and denied operations and document
remaining access in `docs/security.html`. Restrictions limit the damage a
compromised dependency can do after setup. It can still access data and
permissions shared with the host process.

## Project Records Policy

The project's records live in `docs/`. Read them before planning a change and
update them in the same commit as the work they describe.

- [docs/decisions.md](docs/decisions.md): what the user decided, why, and how firmly.
- [docs/architecture.html](docs/architecture.html): the system design, with animated
  diagrams of the full flow and of specific parts.
- [docs/security.html](docs/security.html): trust boundaries, protections, known gaps
  and open questions. Refer to decisions by ID.

Record every decision the user makes about scope, behavior, design, dependencies,
security or process, including changes of mind and rejected alternatives. Skip
routine instructions that do not constrain later work. Do not record your own
choices as the user's; propose them and record them once the user agrees.

Every decision needs What, Why and Confidence: `high` (must), `medium` (try that) or
`low` (we may change). Whenever any of these is missing, ambiguous or in conflict
with an earlier decision, ask the user for it. Never guess a reason or a confidence.
Group the questions and offer likely answers to choose from. Add the row once the
answers are complete, and do not build work on an unsettled decision that would be
hard to undo. When the user changes a decision, edit its row and date, and update
whatever refers to it.

Update the architecture page when components, data flows, interfaces or the delivery
pipeline change. Update the security page when inputs, secrets, dependencies,
permissions, authentication or exposure change. Diagrams are JSON inside each page;
`docs/assets/diagram.js` documents the format and lists data mistakes on the page.
Open a changed page in a browser and check every flow. Describe only what exists and
mark plans as planned. Never put secrets or exploitable details in these files.

## Verification Policy

Use the repository's existing build, lint and test commands. Add meaningful
regression tests for bug fixes and cover new behavior, boundaries and failure
paths. Prefer observable behavior over tests that duplicate implementation.
Use the existing property and mutation testing tools where they help validate
invariants or expose weak assertions.

Run focused checks while iterating. Before committing code, run the affected
template's pre-commit and pre-push gates and the relevant build, including the
release build when compilation, packaging or performance is affected. Review
autofixes and rerun affected checks after the final edit. Run configured manual
mutation checks when changing critical logic or assessing test quality.

For documentation-only changes, verify commands and paths against the actual
configuration, check formatting and links, and run hooks on the changed files.
Hooks configured to always run still apply. Do not add artificial tests or run
unrelated builds merely to validate prose. Changes to executable examples,
configuration or build instructions may require the corresponding commands.

All required checks must pass before committing. If a required check cannot run,
report the blocker and leave the affected work uncommitted unless the user
explicitly accepts that verification gap. Record exact commands, results and
limitations; distinguish static review, local tests, builds, CI and runtime proof.
Never report an unrun check as passing.

## Performance Policy

Treat performance as part of design, alongside correctness and maintainability.
Consider algorithmic cost, allocations, data layout, I/O, concurrency, dependency
weight and build cost. Prefer efficient supported options, but justify tradeoffs
with evidence and avoid speculative complexity.

Before optimization, establish the workload, baseline and success metric. Clarify
missing latency, throughput, memory, startup or resource constraints with the user
when they affect the approach. Profile to identify the bottleneck, then compare
baseline and candidate on representative inputs using the same toolchain,
dependencies, flags and environment.

Use optimized production builds for performance measurements and test their
correctness. Keep debug, coverage and instrumentation overhead out of the final
comparison. Use repeated runs and appropriate warmups; record variability, relevant
tail latency, peak memory, output size and build cost. Preserve reproducible
commands and results, and report regressions as well as gains. A greeting or
pipeline smoke test is not evidence of an application speedup.

Keep profile-guided optimization optional. Separate training inputs from evaluation
inputs, regenerate profiles after relevant source/toolchain/workload changes, and
check the final optimized artifact. Use only modes supported by this template.
Retain the baseline when gains are within noise or violate agreed constraints.
Respect host resource limits and run competing benchmarks or profiling builds
serially.

## Commit Message Policy

Create git commits automatically as work reaches coherent checkpoints unless the
user explicitly asks not to commit, the worktree contains user-owned changes that
cannot be safely separated, or verification has not reached a reasonable commit
point. Keep commits as granular as practical: one commit per independently
reviewable feature, fix, test, documentation update, refactor, performance change,
build change, CI change, chore or revert. Do not mix unrelated concerns to reduce
commit count, or split a behavior change from the tests, documentation and
generated artifacts needed to understand and verify it. Every commit must pass
the required checks and tests described above before it is made.

Every commit must use a Conventional Commits subject and a highly descriptive
body. Use the type matching the change: `feat`, `fix`, `test`, `docs`,
`refactor`, `perf`, `build`, `ci`, `chore` or `revert`. The body is mandatory:
commit descriptions are the durable audit trail and are used for internal logging.

Every commit body and pull request description must use the following four
labels exactly as written, in this order. Start each section on a new line and
fill it with details specific to the change.

```text
What: Describe what changed in this commit or pull request.

Why: Explain the problem or need that motivated the change.

How: Explain how the change was implemented.

Result: State the observed outcome. Include before-and-after behavior or
verification results where relevant, and identify anything still unverified.
```

Use specific evidence such as affected options, issue numbers and generated files.
Avoid vague subjects such as `fix`, `update` or `changes`, bodies that merely
repeat the subject, and unsupported verification claims. A future reader must be
able to understand the task, motivation and implementation from the commit alone.

## Build and Test Commands

Run commands from this repository's root. Use the pinned `rust-toolchain.toml`
toolchain; `nix develop --command "$SHELL"` supplies an optional environment.

```sh
prek run -a
prek run -a --hook-stage pre-push
macos/build && macos/tests/coverage            # on macOS
linux/build && linux/tests/plasma-session      # on Linux
```

On Windows, run `windows\build.ps1` and `cargo test -p app-windows`. Use
`cargo test -p app-core` for focused iteration on shared behavior. The build scripts'
`--dev` option opens the app and asks a running release to step aside, so use it only
when the user wants to see the app.

Hooks run clang-format, rustfmt, Clippy autofixes, Clippy with warnings denied, and
cargo-llvm-cov with an 80% line coverage gate. The native coverage scripts apply the
same gate to C++ and Objective-C++. Keep entry points thin: `main` files are excluded.
Preserve the unsafe-code rules, enabled lint groups and cognitive complexity limit of 15.
Commit proptest regression cases so failures are replayed. Pin new GitHub Actions to a
commit hash with the version in a comment.

Run `prek run --hook-stage manual cargo-mutants --all-files` for mutation testing
when applicable; inspect survivors rather than relying only on coverage.

## Template Performance Guidance

Retain the release profile's fat LTO, single codegen unit, strip and panic settings
unless a measured requirement justifies changing them. Do not add native CPU tuning:
released builds run on other people's computers. Idle cost matters most for an app that
is always running, so set one timer for the next change instead of polling, and measure
wakeups, idle CPU and memory. This template supplies no profile-guided optimization mode.
