# Contributing

Thank you for helping. Code is not the only way: bug reports, translations, documentation, and trying `paios` with another AI, browser or system all help.

- **Small fix:** open a pull request.
- **Something bigger**, or a change to the vault format, the permissions or the commands: [open an issue](https://github.com/Victor-Alves0/Personal-AI-OS/issues/new/choose) first, so that nobody works in vain.
- **Security problem:** [report it in private](SECURITY.md).

Everybody follows the [code of conduct](CODE_OF_CONDUCT.md).

## Build

You need `git` and [Rust](https://rustup.rs) 1.91 or newer. There is nothing else to download.

```sh
git clone https://github.com/Victor-Alves0/Personal-AI-OS
cd Personal-AI-OS
cargo run -p paios -- help
```

Use a separate vault while you develop. On Linux and macOS:

```sh
export PAIOS_VAULT="$(mktemp -d)/vault"
cargo run -p paios -- init
```

In PowerShell, the first line is `$env:PAIOS_VAULT = "$env:TEMP\paios-dev\vault"`.

`paios connect` changes the settings of the AIs installed on your computer, whichever vault you use. To test the bridge without them, see the function `mcp` in [`crates/paios/tests/program.rs`](crates/paios/tests/program.rs).

## Check

CI runs these four on every pull request, the tests on Linux, macOS and Windows:

```sh
cargo test --workspace --locked
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
! grep -q '^source = ' Cargo.lock      # no external crate; in bash
```

The tests create their own temporary home folders and never touch your vault or your AIs. The one for rclone passes without testing anything if `rclone` is not installed.

## Where things are

| Folder | What it does | May not |
|---|---|---|
| `crates/core` | What a memory is, permissions, search | Touch disk, network, clock or randomness |
| `crates/crypto` | Ciphers, password and keys | Know about memories |
| `crates/vault` | The encrypted files, copies and versions | Know what a record means |
| `crates/platform` | What changes between systems | Hold project rules |
| `crates/paios` | The program: commands, session, MCP bridge, copies to clouds, screens | Hold rules about memories |
| `crates/paios/ui` | The page of `paios ui`, in plain HTML, CSS and JavaScript | Load anything from the internet |
| `docs` | [Architecture](docs/architecture/README.md), [vault format](docs/architecture/vault-format.md) and [research](docs/research/README.md) | |

The [architecture](docs/architecture/README.md) explains the reasons. Read its [decisions](docs/architecture/README.md#8-why) before proposing to change one.

## Rules that shape a change

- **No external crates.** Only the standard library and the crates of this repository. The page has no packages and no build step either.
- **Never invent cryptography.** Use what `crates/crypto` offers. Its [`vendor`](crates/crypto/src/vendor/README.md) folder is copied from reviewed projects, and is updated only by copying a newer release, never by hand.
- **Cheap in tokens.** Every conversation of every AI pays for the tools and instructions in `crates/paios/src/mcp.rs`. The test `what_every_conversation_pays` keeps them under 3,000 bytes: make room instead of raising the limit. Answers are short plain text.
- **Private by default.** No telemetry and no connection that the person did not ask for. An AI gets more access only from a person. Never print notes, keys or passwords in errors.
- **Nothing confirmed is lost.** A change to how files are written needs a test that interrupts it. A change to the format also updates the [vault format](docs/architecture/vault-format.md).
- **For everyone.** Search, dates and screens must work in any language. Nothing may assume English, or any other.
- **`unsafe` only in `crates/platform`**, with a comment that says why it is sound.
- **Documentation and code in English**, in short and plain sentences. Many readers are not native speakers.

## Translate the screens

Add your language to [`crates/paios/ui/languages.js`](crates/paios/ui/languages.js): copy the block `pt`, change its code and name, and translate the right side. What is missing appears in English. Then run `cargo run -p paios -- ui` and choose it in Settings.

## Send it

1. Fork the repository and create a branch.
2. Keep each pull request to one subject, with a test when behaviour changes.
3. Add a line to [`CHANGELOG.md`](CHANGELOG.md) if people will notice it.
4. Say what you tested, and what you could not.

Contributions are under [Apache-2.0](LICENSE), like the rest of the project.

## Releasing

For maintainers:

1. Set the version in `Cargo.toml` and run `cargo check`, which updates `Cargo.lock`.
2. In `CHANGELOG.md`, rename `Unreleased` to the version and date, like `## [0.1.0] - 2027-01-31`, and merge.
3. Push the tag, like `v0.1.0`. The [workflow](.github/workflows/release.yml) tests and builds for each system and leaves a **draft** release with checksums.
4. Try the files, then publish the draft.

The programs are not signed with an Apple or Microsoft certificate, so macOS and Windows may warn before opening them.
