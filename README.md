# Personal AI OS

One memory for all your AIs, encrypted, on your own computer.

Each AI keeps its own memory, or none, and you repeat yourself. With `paios`, what Claude Code saves can be found by Codex, Gemini CLI and any other AI that speaks [MCP](https://modelcontextprotocol.io). Stop in one and go on in another: the next one starts knowing where you were. The memory is yours: no account, no server of ours, and it works without internet.

![The memories as a graph, in the browser](docs/screen.png)

> **Status: young.** It works on Linux, macOS and Windows, but the code has had **no independent security review** and the file format may still change. Do not keep your only copy of anything here. [What it does not do](#limits).

- **Private.** Your notes are encrypted on disk and in the copies. You choose what each AI can read.
- **Light.** Nothing runs while the vault is closed.
- **Cheap to read.** Answers are short text, because an AI pays for every token.
- **Rust, with zero external dependencies.** Ciphers are [copied from reviewed projects](crates/crypto/src/vendor/README.md) into this repository, never written by us.

## Install

Download the program for your computer. It is one file, and needs nothing else.

| System | File |
|---|---|
| Linux, Intel or AMD | [paios-x86_64-unknown-linux-musl.tar.gz](https://github.com/Victor-Alves0/Personal-AI-OS/releases/latest/download/paios-x86_64-unknown-linux-musl.tar.gz) |
| Linux, ARM | [paios-aarch64-unknown-linux-musl.tar.gz](https://github.com/Victor-Alves0/Personal-AI-OS/releases/latest/download/paios-aarch64-unknown-linux-musl.tar.gz) |
| macOS, Apple chip | [paios-aarch64-apple-darwin.tar.gz](https://github.com/Victor-Alves0/Personal-AI-OS/releases/latest/download/paios-aarch64-apple-darwin.tar.gz) |
| macOS, Intel | [paios-x86_64-apple-darwin.tar.gz](https://github.com/Victor-Alves0/Personal-AI-OS/releases/latest/download/paios-x86_64-apple-darwin.tar.gz) |
| Windows | [paios-x86_64-pc-windows-msvc.zip](https://github.com/Victor-Alves0/Personal-AI-OS/releases/latest/download/paios-x86_64-pc-windows-msvc.zip) |

On Linux and macOS, in a terminal, with the name of your file:

```sh
FILE=paios-x86_64-unknown-linux-musl
curl -fL https://github.com/Victor-Alves0/Personal-AI-OS/releases/latest/download/$FILE.tar.gz | tar -xz
mkdir -p ~/.local/bin && mv $FILE/paios ~/.local/bin/
paios version              # if it is not found, add ~/.local/bin to your PATH
```

On Windows, extract `paios.exe` to a folder that is in your `Path`, like `%LOCALAPPDATA%\Microsoft\WindowsApps`, and use it in a terminal.

The programs are not signed with an Apple or Microsoft certificate, so the system may warn before opening one that the browser downloaded. `SHA256SUMS`, in [the same place](https://github.com/Victor-Alves0/Personal-AI-OS/releases/latest), tells whether a file arrived whole.

To update, run `paios lock`, close your AIs, and repeat.

<details>
<summary>Or build it yourself, in a minute or two</summary>

1. Install [Rust](https://rustup.rs) 1.91 or newer. It also needs the basic build tools of the system:

   | System | Build tools |
   |---|---|
   | Linux | `gcc`, from your distribution |
   | macOS | `xcode-select --install` |
   | Windows | The Rust installer offers them |

2. In a new terminal, the same on all three:

   ```sh
   cargo install --git https://github.com/Victor-Alves0/Personal-AI-OS paios
   ```

</details>

## First use

```sh
paios init                 # asks for a password, and shows a recovery key
paios unlock               # opens it; by default closes after 15 idle minutes

paios remember "Ana is allergic to peanuts" --tag person
paios search "what is Ana allergic to"

paios connect              # gives the memory to the AIs installed here, and records their sessions
paios ui                   # shows everything in the browser
paios lock
```

Notes can also carry figures, to be added up without reading them one by one:

```sh
paios remember --space money --data amount=12.5 --data category=food
paios query --space money --sum amount --by category
```

`paios help` lists everything.

**Forgot the password?** `paios recover` sets a new one with the recovery key, which is shown only once: write it on paper. `paios recovery` makes another and cancels the one before. Without the password and without the key, nobody can open the vault.

## Connect your AIs

```sh
paios connect              # finds the AIs installed here and sets them up
```

Open a new session of the AI, and say: *"Remember that Ana is allergic to peanuts"*. Then ask another AI what Ana is allergic to.

An AI can also do the installation, but never give it the password: run `paios init` and `paios unlock` yourself, in your own terminal.

| AI | Program | Set up by `paios connect` |
|---|---|---|
| Claude | Claude Code | Yes |
| ChatGPT | Codex | Yes |
| Gemini | Antigravity CLI (`agy`), Gemini CLI | Yes |
| DeepSeek | Inside Claude Code or Codex | Yes, by connecting that program |
| DeepSeek | DeepSeek Harness | `paios connect deepseek` gives the line to paste |
| Any other with MCP | | `paios connect NAME` gives the settings to paste |

What was tested: Claude Code and Codex, sharing the memory in real conversations. Gemini CLI and Antigravity, only up to being connected. DeepSeek Harness and the [sessions](#sessions) of Gemini CLI and Antigravity only follow the documentation. If you use one of them, [tell us how it went](https://github.com/Victor-Alves0/Personal-AI-OS/issues/new/choose).

Chat websites and phone apps cannot reach a program on your computer, so they are not included.

Each AI has its own permissions. By default it reads and writes everything except private notes.

```sh
paios connect codex --read-only --space work
paios clients
paios disconnect codex
```

### Sessions

`paios connect` also adds hooks to Claude Code, Codex, Gemini CLI and Antigravity. While the vault is open, each session becomes one encrypted note: what you asked, the files that changed and, except in Antigravity, the last answer. The next session in the same project, in any of these AIs, starts with a short summary of it. No AI is asked to write it, so the record itself costs no tokens.

In Codex, type `/hooks` and trust the ones of `paios`. Passwords and keys are hidden when they look like one, which cannot recognise all of them.

```sh
paios connect claude --no-sessions   # the memory, without recording
paios config sessions 30d            # how long they are kept; 90d unless you change it
paios config sessions off            # record nothing
```

If you connected an AI before this existed, run `paios connect` again. [How it works](docs/architecture/README.md#sessions-and-passing-them-on).

### Your profile

How you like to work, told to every AI at the start of a session, in any project. Say it to an AI, or write it yourself:

```sh
paios remember "Short answers, and always metric units" --space profile
paios remember "Here we use tabs" --space profile/boat    # only in the project boat
paios profile                      # what is told in this folder
paios config profile off
```

### Where a note came from

A page that an AI read is not something you said. When an AI saves a note, it can say where the content came from: `person` (you said it), `observed` (files or commands), `inferred` (its own conclusion) or `web` (any outside content).

```sh
paios read ID                        # by claude origin=web, according to claude
paios search "opening hours"         # [outside] marks what came from outside
paios query --origin outside         # all of it
paios remember "Opens at nine" --origin web
```

An AI cannot clean it: if it edits an outside note, joins it, or makes another from it and says so, the result is outside too. When you write the text yourself, it is yours. **The origin is what the AI says, not proof.** [How it works](docs/architecture/README.md#the-origin-of-a-note).

### Secrets

Keep a password or an API key, and let an AI **use it without reading it**. The AI writes the request; the vault adds the secret on its way out and takes it out of the answer.

```sh
paios secret add github --to api.github.com --about "my repositories"
paios secret add shop --to api.shop.example/v1 --header X-Api-Key --ai claude
paios secret use github claude free    # off, ask or free
paios secret log                       # what they were used for
```

- **It only goes to the sites you chose**, in the place you chose.
- **Each use asks you first**, in a small window that shows the whole request, unless you make it `free`.
- **For commands in the terminal**, add `--env OPENROUTER_API_KEY`, allow it with `paios secret use NAME terminal ask`, and run `paios run NAME -- COMMAND`. The secret is taken out of what the command writes, but **the command itself can read it**, so allow this only where it is needed.

An AI that was already open sees its first secret when it is opened again. Use keys with few permissions: an AI that may use one can do all that the key can. [How it works](docs/architecture/README.md#secrets).

### Skills

Keep a skill once, and every AI you connected has it. Claude Code, Codex, Gemini CLI, Antigravity and DeepSeek Harness receive it in their own folder; the others ask for it through the bridge.

```sh
paios skill bring                      # those already in your AIs
paios skill bring fill-forms
paios skill add ~/Downloads/fill-forms --to claude --to codex
paios skill add https://github.com/NAME/REPOSITORY --print   # read it first
paios skill off fill-forms codex
paios skills
```

Before the password, it shows what the skill contains, and not whether it is good: **an AI follows a skill and may run its programs**. An AI can propose one, which waits for `paios skill accept`. A skill that is on can be read on the disk, also with the vault locked. [How it works](docs/architecture/README.md#skills).

### Private notes

Save with `--private` what no AI should see. From then on, reading it takes the vault password every time, even in your own terminal. An AI that can run commands does not get around this, because it does not know the password.

```sh
paios remember "My salary is 5000" --private
paios search salary --private      # asks for the password
paios allow claude --for 10m       # asks for the password, then Claude can see them
```

### Old notes

- **What happens to them**: `paios config aging less` makes old notes weigh a little less in the search (the default), `hide` leaves them out, and `off` treats all alike. `paios config old 90d` says when a note is old.
- **A note that nobody used for a year is erased.** Using is writing it, opening it, or you or an AI finding it in a search. You are told 30 days before, on the home screen, in `paios status` and in `paios old`. Pinned and locked notes, the profile and notes with figures always stay. `paios config erase 730d` changes the time and `paios config erase off` turns it off, in all your computers.
- **Pin** a note, and it never gets old: `paios pin ID`.
- **Lock** a note, and nobody edits or forgets it, not even an AI: `paios protect ID`. Unlocking asks for the password.

### Search by meaning

Off unless you turn it on. Then a search also finds notes that say the same in other words, or in another language: "where is my passport" finds "O passaporte está na gaveta".

```sh
paios config meaning on      # downloads a public model of 76 MB, once
paios config meaning off     # and erases it
```

- **Everything happens on your computer.** Only the public files of the model are fetched, from Hugging Face, and they are checked before use. No note or question is sent.
- Names, numbers and exact words still decide. The gain is larger from one language to another.
- It knows more than 100 languages, some better than others. In languages with little text on the internet it helps little, and now and then it puts a worse note first: [measured in 122](docs/research/008-hermeneia.md).

### When it locks

```sh
paios config idle 30m      # without use; 15m unless you change it
paios config max never     # in total; 8h unless you change it
```

When an AI needs the memory and the vault is locked, a small window asks for the password. Press "Not now" and it stays away for a while; `paios config window off` never shows it. In doubt about a window, use `paios unlock` in the terminal.

With `never` in both, the vault stays open until `paios lock` or until the computer restarts.

> What an AI reads goes to the company that runs it. And an AI that can run commands on your computer can also run `paios` as if it were you: only private notes are protected from that. See [security](docs/architecture/README.md#7-security).

## On the screen

`paios ui` shows your memories and does most of this page without typing commands: a live graph, folders inside folders, a timeline, what led to what, the history of each note, permissions of each AI, copies and settings. In English and Portuguese; [adding a language](CONTRIBUTING.md#translate-the-screens) is one list of words.

**Wiki** shows the same notes as an encyclopedia. Each folder and each tag is an article, with sections, references to the notes, categories and links to the others. It is put together when you open it: no AI writes it, and nothing is saved.

It is optional and costs nothing while closed. It answers only to this computer, so not yet to your phone, loads nothing from the internet, and ends by itself a few minutes after the page is closed.

## Copies and other computers

```sh
paios copy ~/Dropbox/memory      # a folder that exists: also on a USB stick, a network disk...
paios copy rclone:drive:memory   # straight to a cloud, without its program
paios copy github:memory         # a private repository, which it creates in your account
paios copies                     # how each one is

paios restore ~/Dropbox/memory   # on the other computer, with any of these
```

The last two use programs you install once, and your accounts stay with them: [rclone](https://rclone.org) for Google Drive, Dropbox, OneDrive and dozens more (`rclone config` creates the name, here `drive`), and [GitHub CLI](https://cli.github.com) with `git` for GitHub (`gh auth login`, or the screen **Copies**, signs in). Another private and empty repository goes as `git:ADDRESS`.

The copies are encrypted and need the same password. They update by themselves while the vault is open, in both directions: a folder at once, a cloud every 10 minutes and a repository every 30, and when the vault opens and closes. `paios copy PLACE --every 2h` changes it. Nobody can put a false vault in the place of yours: each one is signed by its owner, and `paios` warns you at once. On a new computer, compare the vault code that `paios restore` shows with the one you wrote down.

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

## Limits

- **No independent security review.** What is protected, and what is not, is in the [security table](docs/architecture/README.md#7-security).
- While the vault is open, a program running as you can use it, except for private notes.
- If your password leaks, changing it does not protect copies made before. Changing the key of the vault is still to be built.
- Chat websites and phones are not supported.
- Search goes by words, so it often misses a note written in another language, unless you turn on the [search by meaning](#search-by-meaning). Even then it misses some, and earlier days (`--at`) are searched only by words.
- The screens were not yet tested in Firefox or Safari, nor the copies with a real Google Drive, nor secrets and skills with every AI.

## Speed

50,000 real texts in five languages, 40 MB, on a laptop with 4 logical processors: a search takes 2 ms, saving 4 to 15 ms, and opening the vault 2.8 s. It uses 241 MB of memory while open, and no measurable processor time while idle. How it was measured, and compared to what: [study 006](docs/research/006-thesaurus.md).

## Remove it

Run `paios disconnect NAME` for each AI in `paios clients`, then `paios lock` and delete the program, or `cargo uninstall paios` if you built it. Your vault stays where it is until you delete it:

| System | Vault | Settings of this computer |
|---|---|---|
| Linux | `~/.local/share/paios` | `~/.local/state/paios` |
| macOS | `~/Library/Application Support/paios` | The same folder |
| Windows | `%APPDATA%\paios` | `%LOCALAPPDATA%\paios` |

## Help and contributing

- **Question, bug or idea:** [open an issue](https://github.com/Victor-Alves0/Personal-AI-OS/issues/new/choose), in any language. Never paste your password, your recovery key or your vault.
- **Security problem:** [report it in private](SECURITY.md).
- **Code, translations and tests:** see [CONTRIBUTING.md](CONTRIBUTING.md).

What changed is in the [changelog](CHANGELOG.md).

## Documentation

- [The four areas of the project](docs/README.md)
- [Architecture](docs/architecture/README.md), with an editable diagram
- [Vault format](docs/architecture/vault-format.md)
- [Research](docs/research/README.md)

## License

[Apache-2.0](LICENSE). The font of the screens, Host Grotesk, is under the [SIL Open Font License](crates/paios/ui/FONT-LICENSE.txt).
