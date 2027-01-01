# Personal AI OS

One memory for all your AIs, encrypted, on your own computer.

**Status:** Claude Code, Codex and any other AI that speaks MCP can share one memory. Copies and sync are the next stage. The code has had no independent security review, so **do not keep your only copy of anything here**.

## Principles

- **Rust, with zero external dependencies.** Ciphers are [copied from reviewed projects](crates/crypto/src/vendor/README.md) into this repository, never written by us.
- **Cheap to run.** Nothing runs while the vault is closed. Open and idle, it uses no measurable processor time.
- **Cheap to read.** Answers are short text, because an AI pays for every token.
- **Yours.** No account, no server, no internet.

## Try it

Needs [Rust](https://rustup.rs) 1.91 or newer.

```sh
cargo install --path crates/paios

paios init                 # creates the vault and asks for a password
paios unlock               # opens it; closes by itself after 15 idle minutes

paios remember "Ana is allergic to peanuts" --tag person
paios search "what can Ana not eat"
paios remember --space money --data amount=12.5 --data category=food
paios query --space money --sum amount --by category

paios lock
```

`paios help` lists everything. Nobody can recover a lost password.

## Connect your AIs

```sh
paios connect              # finds Claude Code and Codex and sets them up
```

Or ask your AI: *"Install Personal AI OS from this repository and run `paios connect`."* The one thing it cannot do for you is the password: run `paios init` and `paios unlock` yourself, in your own terminal.

Each AI has its own permissions. By default it reads and writes everything except notes marked `--private`.

```sh
paios connect codex --read-only --space work
paios clients
paios disconnect codex
```

For any other AI, `paios connect NAME` prints the settings to paste.

> What an AI reads goes to the company that runs it. And an AI that can run commands on your computer can also run `paios` as if it were you, so these permissions are a guard rail, not a wall. See [security](docs/architecture/README.md#7-security).

## Measured

50,000 real texts in five languages, 40 MB, on a 4-core laptop:

| | |
|---|---|
| Search | 2 ms (median) |
| Save, confirmed on disk | 4 to 15 ms |
| Open the vault | 2.8 s, of which 0.8 s protect the password |
| Memory while open | 241 MB |
| Program size | under 1 MB |

How, and compared to what: [study 006](docs/research/006-thesaurus.md).

## Documentation

- [The four areas of the project](docs/README.md)
- [Architecture](docs/architecture/README.md), with an editable diagram
- [Vault format](docs/architecture/vault-format.md)
- [Research](docs/research/README.md)

## License

[Apache-2.0](LICENSE).
