# template-desktop

See [AGENTS.md](AGENTS.md) for the working, verification, performance and commit policies.
Project records: [decisions](docs/decisions.md), [architecture](docs/architecture.html) and
[security](docs/security.html). GitHub shows the HTML pages as source; open them from a checkout.

Desktop app template for macOS, KDE Plasma and Windows. A shared Rust core holds the
behavior, and each platform has a small native app. Releases update themselves with
signed downloads. Hooks run via [prek](https://prek.j178.dev).

```
src/            shared core: behavior, settings defaults and text, no platform code
bridge/         typed CXX interface to the core for C++ and Objective-C++
macos/          menu-bar app and window (Objective-C++, AppKit)
linux/          Plasma tray app and window (C++, Qt 6), AppImage
windows/        notification-area app and window (Rust, Win32)
release/        trusted signing keys, key setup, release plan
tools/rename    gives the template your app's name
```

The sample app is a timer. It counts while it runs and someone is present, so it holds
when the screen locks or the computer sleeps. Closing the window keeps the app in the
menu bar or tray. Opening the app again shows the window. Choose Quit to end it.

## Start a project

Rename first. Installed apps find their updates by these names, so they should not
change after the first release.

```sh
tools/rename Notes com.example.notes example/notes   # name, identifier, GitHub repository
prek install                                         # install pre-commit + pre-push hooks
```

Then put your behavior in `src/`, extend `bridge/` for C++ and Objective-C++, and show
the result in each native folder. If you support fewer platforms, delete the native folder,
its CI job, and its steps in `.github/workflows/release.yml`. `bridge/` serves macOS and Linux.
Replace the sample icon in `macos/AppDelegate.mm`, `linux/kde/app.svg` and `windows/src/icon.rs`.

## Run

The Rust toolchain is pinned in `rust-toolchain.toml`; rustup downloads it automatically.

| Platform | Needs | Build and open |
|---|---|---|
| macOS 14.2+ | Apple Command Line Tools | `macos/build --dev` |
| KDE Plasma on Wayland, x86-64 | C++20 compiler, CMake, pkg-config, Qt 6.7+, KStatusNotifierItem 6 | `linux/build --dev` |
| Windows 11 | Visual Studio C++ build tools, PowerShell 7.3+ | `windows\build.ps1 -Dev` |

On Ubuntu 26.04, install `qt6-base-dev`, `qt6-wayland`, `qt6-svg-plugins` and
`libkf6statusnotifieritem-dev`.

These build **Template Dev**, which has its own identity and never updates itself. It
asks a running release to step aside, and the release comes back when Dev ends. Without
the option, the scripts only build.

## Linux permissions

Before Qt starts, KDE asks Landlock to deny TCP binding on ABI 4 or later. It
retains file access, D-Bus, Wayland, outgoing connections and subprocesses for
settings, desktop integration and signed updates. The shared core, macOS and
Windows are unchanged.

Edit [the policy](linux/Permissions.cpp) or remove the call in
[main](linux/kde/main.cpp). Linux builds need kernel headers with Landlock
support. The optional seccomp filter limits process inspection and kernel
instrumentation.

Missing kernel support leaves the program running. Set
`TEMPLATE_SECURITY_DIAGNOSTICS=1` for status on stderr. Review
[remaining access](docs/security.html#permissions) and update the permission tests
as features change.

```sh
linux/build
TEMPLATE_SECURITY_DIAGNOSTICS=1 target/linux/template-kde-dev --version
```

Opting in to seccomp requires the system libseccomp development files
(`libseccomp-dev` on Ubuntu) and the library at runtime.

```sh
# Optional seccomp build
cmake -S linux -B target/seccomp -DCMAKE_BUILD_TYPE=Release -DAPP_SECCOMP=ON
cmake --build target/seccomp --target template-kde-dev
```

## Checks

```sh
cargo test -p app-core               # shared behavior, on any system
prek run -a                          # pre-commit hooks
prek run -a --hook-stage pre-push    # pre-push hooks
```

- pre-commit: `clang-format`, `cargo fmt`, `cargo clippy --fix`, `cargo clippy -D warnings`
- pre-push: `cargo clippy -D warnings`, `cargo llvm-cov` (tests + coverage gate), and
  tests of the release and rename scripts when those change

The hooks cannot test another platform's app. CI builds and tests all three. Run your own
platform's tests before you push:

| Platform | Tests |
|---|---|
| macOS | `macos/tests/coverage` runs the app, the updater and the switch to Dev |
| Linux | `linux/tests/plasma-session` does the same in a private KWin session; `linux/tests/coverage` measures it; `linux/tests/lint target/linux-coverage` then runs clang-tidy and cppcheck |
| Windows | `cargo test -p app-windows` |

From another system with `rustup target add x86_64-pc-windows-msvc`, this checks the Windows
code without running it:

```sh
cargo clippy -p app-windows --all-targets --target x86_64-pc-windows-msvc -- -D warnings
```

Opinionated defaults:

- Clippy `pedantic`, `nursery` and `cargo` groups. The core forbids `unsafe`; the Windows
  app uses it only for Win32 calls, each with a `SAFETY` comment.
- C++ and Objective-C++ warnings are errors.
- Release profile: fat LTO, 1 codegen unit, stripped, `panic = "abort"`. Unlike the other
  templates, builds do not use `target-cpu=native`, because they run on other computers.

## Releases

Nothing is published until you create a signing key. Choose a path outside the repository:

```sh
release/new-key ~/keys/notes-release
gh secret set APP_RELEASE_SIGNING_KEY < ~/keys/notes-release
```

The first command adds the public half to `release/signers`; commit it. **Back up the
private key.** Installed apps trust only the keys they were built with, so without it they
can never be updated again.

From then on, `.github/workflows/release.yml` runs every Monday and on demand. If `main`
has new commits, it tests and builds every platform, signs each file and publishes them
together as `vYYYY.MM.DD`:

| File | Runs on |
|---|---|
| `Template-macOS.zip` | Apple Silicon and Intel |
| `Template-Windows-x64.zip` | x64, and Arm through emulation |
| `Template-Linux-KDE-x86_64.AppImage` | Plasma Wayland on Ubuntu 26.04 or a system with compatible libraries |

The macOS and Windows releases and the KDE AppImage check for updates at launch and
once a day by default. They compare versions, verify the signature before unpacking,
replace the app in one step and offer **Restart to Finish Update**. The repository must
be public, since apps download without signing in.

The template has no Apple notarization or Windows Authenticode signature. Both systems
warn on the first launch, and Smart App Control blocks the Windows app. `Template.exe`
has no icon of its own in Explorer.

## Per-user settings

Uncheck **Automatic updates** in the menu bar or tray to stop launch and daily
checks. The choice survives restarts. A check already in progress can finish.
**Check for Updates…** still checks and installs a verified release. On macOS and
Windows, `--check-for-updates` works too. Turning automatic checks back on starts a
check immediately unless an update is already in progress or waiting for a restart.
Dev and native Linux packages such as the Nix build have no built-in updater.

### Disable checks before first launch

To avoid even the first request on a managed computer, set the preference before
opening the app. These examples use the original template identifier. Substitute
the identifier passed to `tools/rename`, such as `com.example.notes`. The user can
change the preference later.

| Platform | Per-user setting |
|---|---|
| macOS | `defaults write io.github.napolitain.template AutomaticUpdates -bool false` |
| Windows | `reg.exe add HKCU\Software\io.github.napolitain.template /v AutomaticUpdates /t REG_DWORD /d 0 /f` |
| Linux AppImage | Add the lines below to `$XDG_CONFIG_HOME/io.github.napolitain.template/settings.conf`. If the config home is unset or relative, use `~/.config` as its base. |

```ini
[General]
AutomaticUpdates=false
```

Linux reads managed symlinks and read-only files. It leaves them in place and shows
**Could not save setting** if you try to change a value from the tray. Writes to
ordinary files preserve other keys, comments and sections.

### Add a preference

Define its type, default and shared behavior in [src/settings.rs](src/settings.rs).
Expose the calls for the C++ and Objective-C++ adapters in [bridge/](bridge/).
Store the value under the app identifier in [macOS user defaults](macos/Settings.mm),
[the Windows registry](windows/src/settings.rs) or [a plain Linux file](linux/Settings.cpp).
The Linux store has no Qt or KDE dependency. Dev uses the identifier with `.dev`
appended. Keep the menu in sync with the last saved value if a write fails.

## Optional Nix package and shell

Installing the tools directly remains supported. With Nix flakes enabled:

```sh
nix run                              # the KDE app, on x86-64 Linux
nix develop --command "$SHELL"       # keep your shell, aliases and prompt
```

The shell supports x86_64/aarch64 Linux and Apple Silicon macOS. Rustup still installs
the compiler from `rust-toolchain.toml`; the package uses the compiler in nixpkgs. On
macOS, the native app still needs Apple's Command Line Tools. To refresh, run
`nix flake update nixpkgs` and commit the lock file.

## Complexity

Functions above a cognitive complexity of 15 fail: Clippy's `cognitive_complexity` checks
Rust (`clippy.toml`), and clang-tidy checks the KDE app (`linux/.clang-tidy`). Nothing
measures the Objective-C++ code. Refactoring is manual.

## Coverage

Each part must reach 80% line coverage:

- [cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov) (`cargo install --locked cargo-llvm-cov`)
  measures the core and the portable Windows modules on pre-push, and the whole Windows app in CI.
- `macos/tests/coverage` and `linux/tests/coverage` measure the native sources.

`main` functions and the generated bridge are excluded.

## Property-based and mutation testing

[proptest](https://proptest-rs.github.io/proptest/) runs with `cargo test`; see
`tests/timer.rs`. Commit failing cases saved in `proptest-regressions/`.

[cargo-mutants](https://mutants.rs) (`cargo install --locked cargo-mutants`) tests the core
on demand and weekly in CI. It fails if any mutant is missed:

```sh
prek run --hook-stage manual cargo-mutants --all-files
```

There is no profile-guided optimization mode: the sample has no workload to train on.
