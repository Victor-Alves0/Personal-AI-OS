# Changelog

What people notice in each version, in the format of [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

### Added

- Wiki, in the screens: the notes as an encyclopedia, where each folder and each tag is an article with sections, references, categories and links.
- The origin of each note: an AI says whether the person said it, or it was seen in files, concluded, or read on the web. What came from outside is marked `[outside]` in the search, in the lists and in the profile, and stays marked when an AI edits it, joins it or makes another note from it. `--origin` says it in `paios remember`, and filters `search` and `query`. It is what the AI says, not proof.
- Search by meaning, optional and off by default: finds notes that say the same in other words or in another language. `paios config meaning on`, or the switch in Settings, downloads a public model of 76 MB, and everything is calculated on this computer. `off` erases it.

### Changed

- The screens no longer have the presentation mode. **Hide private** still takes the private notes out of sight.
- **Update `paios` in all your computers.** Version 0.1.0 does not show a note that has an origin: it warns about the record and keeps it. If a note was edited with an origin, 0.1.0 still shows the text from before.
- `paios import` marks notes as imported, from outside, when the file says neither who wrote them (`by`) nor their `origin`. What `paios export` writes says who, and comes back as it was.

## [0.1.0] - 2027-01-02

The first version. The code has had no independent security review, so keep another copy of what matters.

### Added

- Encrypted vault, with notes that are saved, searched, read, counted, added up, forgotten, imported and exported in the terminal, on Linux, macOS and Windows ([#7](https://github.com/Victor-Alves0/Personal-AI-OS/pull/7)).
- `paios connect`: Claude Code, Codex and other AIs share the memory through MCP, each with its own permissions ([#8](https://github.com/Victor-Alves0/Personal-AI-OS/pull/8)). Also Antigravity, Gemini CLI and DeepSeek ([#9](https://github.com/Victor-Alves0/Personal-AI-OS/pull/9)).
- Private notes, which ask for the password on every reading, and `paios allow` to show them to one AI for a while ([#9](https://github.com/Victor-Alves0/Personal-AI-OS/pull/9)).
- `paios config`: when the vault locks by itself ([#9](https://github.com/Victor-Alves0/Personal-AI-OS/pull/9)).
- `paios copy` and `paios restore`: encrypted copies and sync through any folder ([#10](https://github.com/Victor-Alves0/Personal-AI-OS/pull/10)), through a cloud with rclone, or through a private git repository ([#15](https://github.com/Victor-Alves0/Personal-AI-OS/pull/15)).
- Recovery key for a forgotten password ([#12](https://github.com/Victor-Alves0/Personal-AI-OS/pull/12)).
- Signature of the owner, with Ed25519 and ML-DSA-65: a false vault is refused and announced ([#13](https://github.com/Victor-Alves0/Personal-AI-OS/pull/13)).
- Versions: the history of a note, and earlier days of the whole vault ([#14](https://github.com/Victor-Alves0/Personal-AI-OS/pull/14)).
- `paios ui`: everything in the browser, in English and Portuguese ([#16](https://github.com/Victor-Alves0/Personal-AI-OS/pull/16)).
- Sessions: each session of Claude Code, Codex, Gemini CLI or Antigravity is recorded by `paios` as one note, and the next one in the same project starts from it. `paios connect --no-sessions` and `paios config sessions off` turn it off ([#17](https://github.com/Victor-Alves0/Personal-AI-OS/pull/17)).
- Profile: how the person likes to work, kept in the folder `profile` and told to every AI at the start of a session. `paios profile` shows it, and `paios config profile off` turns it off ([#19](https://github.com/Victor-Alves0/Personal-AI-OS/pull/19)).
- A small window asks for the password when an AI needs the memory and the vault is locked. `paios config window off` turns it off ([#21](https://github.com/Victor-Alves0/Personal-AI-OS/pull/21)).
- Skills: kept once in the vault, with history, and given to each AI that the person chooses, in the terminal and on the screens. `paios skill bring` takes those already in the AIs, and `paios skill add` a folder or a git address ([#23](https://github.com/Victor-Alves0/Personal-AI-OS/pull/23)).
- Secrets: passwords and API keys that an AI uses without reading, only in the sites that the person chose, asking first. `paios run` gives them to a command in the terminal ([#24](https://github.com/Victor-Alves0/Personal-AI-OS/pull/24)).
- `paios copy github:NAME` creates the private repository, and the screen of the copies signs in to GitHub. `--every` says how often a cloud or a repository is updated ([#27](https://github.com/Victor-Alves0/Personal-AI-OS/pull/27)).
- A note that nobody used for a year is erased, 30 days after a notice. Pinned and locked notes, the profile and notes with figures stay. `paios config erase off` turns it off ([#26](https://github.com/Victor-Alves0/Personal-AI-OS/pull/26)).
- Notes can be pinned, for them never to be old, and locked, for nobody to change them. The person says when a note is old, and whether it weighs less, is left out or is like the others ([#25](https://github.com/Victor-Alves0/Personal-AI-OS/pull/25)).
- Old notes weigh a little less in the search, which `paios config aging off` turns off. `paios similar` finds repeated notes and `paios join` joins them, keeping the originals ([#22](https://github.com/Victor-Alves0/Personal-AI-OS/pull/22)).

### Changed

- The vault format is now version 2. Vaults made before [#13](https://github.com/Victor-Alves0/Personal-AI-OS/pull/13) do not open.

### Fixed

- Opening the vault right after it locked could say that it was already open.
- Questions in ordinary words found nothing in a vault with few notes ([#22](https://github.com/Victor-Alves0/Personal-AI-OS/pull/22)).
