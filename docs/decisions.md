# Decisions

What the user decided for this project, and why. [AGENTS.md](../AGENTS.md#project-records-policy)
says when to add a row and when to ask the user first.

| ID    | Date       | What                                                                                                                                                                           | Why                                                                                                                                                                          | Confidence |
| ----- | ---------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------- |
| D-001 | 2026-12-25 | Pre-push hooks and CI fail below 80% test coverage                                                                                                                             | Catch untested code and guard agent-written code                                                                                                                             | `high`     |
| D-002 | 2026-12-25 | Checks are prek hooks with every available autofix; CI runs the same hooks                                                                                                     | Fast feedback, one definition of the checks, no manual cleanup; prek is fast and simple                                                                                      | `high`     |
| D-003 | 2026-12-25 | Use the latest stable compatible languages, tools and dependencies                                                                                                             | Modern features, security and other fixes, performance, and no upgrade debt                                                                                                  | `high`     |
| D-004 | 2026-12-25 | Usually prefer low-level, or low-level enough, APIs. Ask the user again at the start of each project                                                                           | Low-level APIs are usually more powerful and flexible                                                                                                                        | `high`     |
| D-005 | 2026-12-25 | Use property tests where they fit. Run mutation testing sometimes, not on every push                                                                                           | Coverage can be inflated with worthless tests; mutation testing keeps unit tests in check, and generated inputs find unexpected cases. The right mix depends on the use case | `high`     |
| D-006 | 2026-12-25 | Commit automatically at checkpoints, with Conventional Commits and What, Why, How and Result                                                                                   | Audit trail, easy review and undo, and context for agents: `git blame` should show why a change was made and its impact                                                      | `high`     |
| D-007 | 2026-12-25 | Prefer tools installed on the system; the Nix shell is optional                                                                                                                | The flake gives reproducible tools, but system tools are preferred when possible                                                                                             | `medium`   |
| D-008 | 2026-12-25 | Keep decisions, architecture and security records in `docs/`, with animated diagrams                                                                                           | Easy for people and agents to understand, keeps security visible, and missing information leads to a question instead of a guess                                             | `medium`   |
| D-009 | 2026-12-25 | Forbid unsafe code in the shared core; enable the Clippy `pedantic` and `nursery` groups. The Windows app may use it only to call Win32, with a `SAFETY` comment on each block | Memory safety and idiomatic code; strictness is easier to relax than add                                                                                                     | `medium`   |
| D-010 | 2026-12-25 | Limit function complexity (cognitive 15); refactor instead of suppressing                                                                                                      | Readable code, and a guard on agent-written code                                                                                                                             | `high`     |
| D-011 | 2026-12-25 | Release builds favor speed: fat LTO and stripping. They target the baseline CPU, because they run on other people’s machines                                                   | Maximum speed                                                                                                                                                                | `high`     |
| D-012 | 2026-12-25 | One template for every desktop: a shared Rust core and one native folder per platform, shaped like `drink`                                                                     | Most apps are cross-platform                                                                                                                                                 | `high`     |
| D-013 | 2026-12-26 | Native interface on each platform: AppKit, Qt with KDE Frameworks, and Win32. No cross-platform toolkit                                                                        | It feels better to use                                                                                                                                                       | `medium`   |
| D-014 | 2026-12-25 | Write the macOS app in Objective-C++                                                                                                                                           | Reuses the AppKit code and the C++ bridge from `drink`                                                                                                                       | `medium`   |
| D-015 | 2026-12-26 | Signed automatic updates from the start, built and signed by CI                                                                                                                | It makes it possible to distribute apps. The user is not sure it is needed, so confirm for each project                                                                      | `medium`   |
| D-016 | 2026-12-27 | Use typed Rust defaults and per-user settings in macOS user defaults, HKCU and a toolkit-independent XDG file. Use separate release and Dev identities.                        | Let each project keep its own preferences across launches and keep Linux storage independent of KDE.                                                                         | `medium`   |
| D-017 | 2026-12-27 | Offer a persistent Automatic updates toggle in self-updating releases. Default to on, allow opting out before launch and keep manual checks available.                         | People on managed computers need control over background requests while retaining a way to install a verified update.                                                        | `medium`   |

These first rows come from the template. They apply to projects created from it until
the user changes them.

## Columns

- **ID**: `D-001`, `D-002` and so on. Never reuse one; other documents refer to it.
- **Date**: when the user made or last changed the decision, as `YYYY-MM-DD`.
- **What**: the choice, specific enough to check whether the project follows it.
- **Why**: the user's reason, including constraints and rejected alternatives.
- **Confidence**: how firmly the user holds the choice.

| Confidence | Meaning       | What an agent may do                                         |
| ---------- | ------------- | ------------------------------------------------------------ |
| `high`     | Must          | Follow it. Ask before doing anything that conflicts with it. |
| `medium`   | Try that      | Follow it. Suggest a change if evidence points elsewhere.    |
| `low`      | We may change | Follow it, but keep it cheap to replace.                     |

When the user changes a decision, edit its row and date; Git keeps the earlier version.
