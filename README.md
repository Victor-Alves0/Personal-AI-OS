# Personal AI OS

One memory for all your AIs, encrypted, on your own computer.

**Status:** Claude Code, Codex, Gemini, DeepSeek and any other AI that speaks MCP can share one memory, with encrypted copies and sync through any folder, cloud or private GitHub repository. The code has had no independent security review, so **do not keep your only copy of anything here**.

## Principles

- **Rust, with zero external dependencies.** Ciphers are [copied from reviewed projects](crates/crypto/src/vendor/README.md) into this repository, never written by us.
- **Cheap to run.** Nothing runs while the vault is closed. Open and idle, it uses no measurable processor time.
- **Cheap to read.** Answers are short text, because an AI pays for every token.
- **Yours.** No account, no server, no internet.

## Try it

Needs [Rust](https://rustup.rs) 1.91 or newer.

```sh
cargo install --path crates/paios

paios init                 # asks for a password, and shows a recovery key
paios unlock               # opens it; by default closes after 15 idle minutes

paios remember "Ana is allergic to peanuts" --tag person
paios search "what can Ana not eat"
paios remember --space money --data amount=12.5 --data category=food
paios query --space money --sum amount --by category

paios lock
```

`paios help` lists everything.

**Forgot the password?** `paios recover` sets a new one with the recovery key, which is shown only once: write it on paper. `paios recovery` makes another and cancels the one before. Without the password and without the key, nobody can open the vault.

## On the screen

```sh
paios ui                   # opens in your browser
```

![The memories as a graph, in the browser](docs/screen.png)

Everything above, and the rest of this page, without typing commands: a live graph, folders inside folders, a timeline, what led to what, the history of each note, permissions of each AI, copies and settings. In English and Portuguese; [adding a language](crates/paios/ui/languages.js) is one list of words.

It is optional and costs nothing while closed. It answers only to this computer, so not yet to your phone, loads nothing from the internet, and ends by itself a few minutes after the page is closed.

## Connect your AIs

```sh
paios connect              # finds the AIs installed here and sets them up
```

Or ask your AI: *"Install Personal AI OS from this repository and run `paios connect`."* The one thing it cannot do for you is the password: run `paios init` and `paios unlock` yourself, in your own terminal.

| AI | Program | Set up by `paios connect` |
|---|---|---|
| Claude | Claude Code | Yes |
| ChatGPT | Codex | Yes |
| Gemini | Antigravity CLI (`agy`), Gemini CLI | Yes |
| DeepSeek | Inside Claude Code or Codex | Yes, by connecting that program |
| DeepSeek | DeepSeek Harness | `paios connect deepseek` gives the line to paste |
| Any other with MCP | | `paios connect NAME` gives the settings to paste |

Chat websites and phone apps cannot reach a program on your computer, so they are not included.

Each AI has its own permissions. By default it reads and writes everything except private notes.

```sh
paios connect codex --read-only --space work
paios clients
paios disconnect codex
```

### Private notes

Save with `--private` what no AI should see. From then on, reading it takes the vault password every time, even in your own terminal. An AI that can run commands does not get around this, because it does not know the password.

```sh
paios remember "My salary is 5000" --private
paios search salary --private      # asks for the password
paios allow claude --for 10m       # asks for the password, then Claude can see them
```

### When it locks

```sh
paios config idle 30m      # without use; 15m unless you change it
paios config max never     # in total; 8h unless you change it
```

With `never` in both, the vault stays open until `paios lock` or until the computer restarts.

> What an AI reads goes to the company that runs it. And an AI that can run commands on your computer can also run `paios` as if it were you: only private notes are protected from that. See [security](docs/architecture/README.md#7-security).

## Copies and other computers

```sh
paios copy ~/Dropbox/memory      # or a USB stick, a network disk, Google Drive, Syncthing...
paios copy rclone:drive:memory   # straight to a cloud, without its program
paios copy git:https://github.com/you/memory   # a new, private and empty repository
paios copies                     # how each one is

paios restore ~/Dropbox/memory   # on the other computer, with any of these
```

The last two use programs you install once, and your accounts stay with them: [rclone](https://rclone.org) for Google Drive, Dropbox, OneDrive and dozens more (`rclone config` creates the name, here `drive`), and `git` for GitHub and others (`gh auth setup-git` signs in).

The copies are encrypted and need the same password. They update by themselves while the vault is open, in both directions. Nobody can put a false vault in the place of yours: each one is signed by its owner, and `paios` warns you at once. On a new computer, compare the vault code that `paios restore` shows with the one you wrote down.

Repeat `paios copy` for as many places as you want: two are better than one, and one of them should usually be disconnected.

## Going back

Every edit is kept. And each copy keeps how the vault was on earlier days: 7 days, 4 weeks and 12 months, unless you change it.

```sh
paios history ID                     # the versions of a note
paios revert ID 1                    # take it back to the first

paios versions                       # the days kept in the copies
paios search "peanuts" --at 2027-01-15
paios revert ID --at 2027-01-15      # brings back even what was forgotten

paios forget ID --everywhere         # out of the versions too
paios config versions 7/4/12         # days/weeks/months, or off
```

A forgotten note stays in the earlier versions until they expire, up to a year. For what must really go, such as a password saved by mistake, use `--everywhere`.

## Measured

50,000 real texts in five languages, 40 MB, on a 4-core laptop:

| | |
|---|---|
| Search | 2 ms (median) |
| Save, confirmed on disk | 4 to 15 ms |
| Open the vault | 2.8 s, of which 0.8 s protect the password |
| First copy of everything | 1.9 s |
| Checking an up-to-date copy | 32 ms |
| One more daily version | 8 KB, plus the files rewritten by `forget` |
| Searching an earlier version | 1.4 s |
| Memory while open | 241 MB |
| Screens, with 10,000 notes | Open in 0.4 s, change in 0.1 s, 7 MB in the program |
| Program size | 2.0 MB |

How, and compared to what: [study 006](docs/research/006-thesaurus.md).

## Documentation

- [The four areas of the project](docs/README.md)
- [Architecture](docs/architecture/README.md), with an editable diagram
- [Vault format](docs/architecture/vault-format.md)
- [Research](docs/research/README.md)

## License

[Apache-2.0](LICENSE). The font of the screens, Host Grotesk, is under the [SIL Open Font License](crates/paios/ui/FONT-LICENSE.txt).
