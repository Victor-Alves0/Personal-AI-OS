# Architecture

**Version 0.10** · January 2, 2027 · Stages 1 to 5 and 7 to 10 built

Editable diagram: [`architecture.drawio`](architecture.drawio) · [open in draw.io](https://app.diagrams.net/#Uhttps%3A%2F%2Fraw.githubusercontent.com%2FVictor-Alves0%2FPersonal-AI-OS%2Fmain%2Fdocs%2Farchitecture%2Farchitecture.drawio) · [in Portuguese](https://app.diagrams.net/#Uhttps%3A%2F%2Fraw.githubusercontent.com%2FVictor-Alves0%2FPersonal-AI-OS%2Fmain%2Fdocs%2Farchitecture%2Farquitetura.drawio)

## 1. Goal

A program on the person's own machine that gives all their AIs the same memory, kept safely and in more than one place.

| Requirement | Means |
|---|---|
| **Theirs** | Works with no account, no third-party server and no internet |
| **Safe** | Nothing readable on disk or in the copies |
| **Light** | While unused, takes no processor time or memory |
| **Cheap to read** | Spends as few AI tokens as possible |
| **Durable** | A power cut loses nothing that was confirmed |
| **Portable** | Linux, Windows and macOS first; phones later |
| **No dependencies** | Only Rust's standard library, with ciphers copied into the repository |

**Not a goal:** running chat models, replacing a password manager, or serving several people from one vault.

## 2. Overview

![Overview](1-overview.png)

A single executable, `paios`, plays three roles:

| Command | Role | Lives while | State |
|---|---|---|---|
| `paios unlock` | Asks for the password and starts the **core** | The vault is open | Built |
| `paios search` and others | One-off command | The task lasts | Built |
| `paios mcp` | **Bridge** between an AI and the core | The AI is open | Built |
| `paios hook` | An AI program tells what happens in a session | A few milliseconds | Built |
| `paios ui` | The screens, in the browser | The page is open | Built |
| `paios copy`, `paios sync` | Copies the vault to folders, clouds and repositories | The vault is open | Built |

Claude Code and Codex already know how to start a program by command, so there is no service to install.

## 3. In the background, or only when called?

**Only when called, as a session.** The core is born when the person opens the vault and ends by itself.

![On and off](2-on-and-off.png)

| Mode | For | Against |
|---|---|---|
| Always in the background | Immediate answer | Consumes while unused; keys exposed for longer; a service to install on each system |
| One process per call | Nothing stays in memory | Would ask for the password **on every call**, with a wait each time |
| **Session on demand** | One password per session, nothing running when closed | The vault must be opened before use |

- **A closed vault and a finished core are the same thing.** There is no "locked" core with forgotten keys.
- It closes after 15 minutes without use, 8 hours in total, or by command. `paios config` changes or turns off either time. Time asleep counts.
- **The password never goes through the AI.**
- Copying happens while the vault is open. Closed, nothing changes, so there is nothing to copy.

This revises [study 003](../research/003-hermes.md), which suggested a resident program over HTTP.

## 4. How it works

### Saving

1. The core checks permission, size and format.
2. The record gets an identifier, author and date, and is encrypted.
3. The line is added to the file, and the system confirms it reached the disk.
4. **Only then** is the answer given, and the index updated.

An identical note is not saved twice. Notes with figures are the exception: two equal expenses may both be real.

### Searching

1. Filters by permission, space, tags and validity come **before** the search.
2. Words are weighted by rarity (BM25). Similar spellings count less. Scripts without spaces are compared by pairs of characters.
3. The answer has one line per result, or "nothing found". When only part of the question matched, it says "weak matches". With fewer than 20 notes, less of it has to match.
4. The AI chooses, and asks for the text with `read`.

### Searching by meaning

Optional, and off by default. `paios config meaning on` downloads a small public model ([study 008](../research/008-hermeneia.md)), and the search then also finds what says the same in other words or languages.

1. **The model is a table** with a list of 256 numbers, a vector, for each of 250,000 pieces of words. The vector of a text is the average of its pieces, and two texts are close when their vectors point the same way. This is plain Rust in `core`, without a neural network to run.
2. **The same filters come before.** A note that the AI may not see is not compared, and does not change the result for the others.
3. **Words and meaning are added.** The words weigh as much as the part of the question that they found, so a name or a number still decides. What the words do not find, as in another language, is left to the meaning.
4. **A note without any word of the question appears only if it is clearly closer than the others usually are.** If none is, the answer is still "nothing found".
5. A long note is compared in parts of 128 pieces, and the closest part counts. It is also the excerpt shown.

- **No language is treated apart.** There is no list of common words: the model itself gives short vectors to pieces that say little, in any language.
- **Only the two public files are fetched**, by the `curl` of the system, from a fixed version. Their size and SHA-512 are in the program, and another content is refused. Nothing about the person is sent.
- **The vectors of the notes stay in memory**, and are made again at every opening. They say something about the notes, so they never touch the disk.
- If the files are missing or damaged, the search goes by words, and the person is told.
- The choice is of each computer. Searches in earlier days (`--at`) go by words.

### Old and repeated notes

**By default, age only decides between similar results.** In the search a note loses 5% of its score in a month and never more than 10%, so one that is 12% better always wins, however old. Correcting a note makes it recent again. The folder `profile` and pinned notes do not age. The person can change the time (`paios config old`), leave old notes out of the search (`paios config aging hide`), which then says so when it finds nothing and still reaches them by date, or turn it all off.

**A note that nobody used for a year is erased**, unless the person chooses another time or `off`. Pinned and locked notes, the profile, sessions, which have their own time, and notes with figures are not.

- **First a notice, for 30 days**: on the home screen, in `paios status` and in `paios old`. The 30 days count from when this computer saw the note waiting, so importing old notes, or a wrong clock, erases nothing at once.
- **The choice is in the vault**, or one computer would erase what another was told to keep. Erasing sooner takes the password.
- The earlier versions in the copies still have the note, for as long as they keep any. Without copies, it is gone.
- **Using a note is writing it, opening it, or receiving it from a search, a list or a read**, by an AI or by the person. A weak match, a count and an export are not uses. The use goes into the vault, for the other computers to know, and only if the last one is more than 30 days old: at most 12 small records a year for each note. It does not change the order of the search ([study 007](../research/007-lethe.md#3-counting-what-is-read)).
- A use in a computer that did not meet the others for months does not save the note.

**A locked note is not edited, joined or forgotten** by an AI or by the person, until it is unlocked with the password. The lock and the pin are records apart from the note, so an edit does not lose them and no AI can set them through the bridge. Two computers that change a note before they meet can still bring a conflict.

**Repeated notes are joined only by request.** `paios similar` shows groups of notes that say almost the same, and `paios join ID ID...` joins them. An AI does the same with `query` and `remember`, without another tool.

- The first note stays, with the tags of all and the others in `from`. `--text` gives it another text.
- The others get `until` with the current moment: they leave the search, and `read` still opens them. `paios revert` undoes it.
- If one of them is private, so is the result. An AI is only told about notes it may see, and cannot join the others.
- Notes with other numbers or dates are not proposed, and those with figures in `data`, which include sessions, cannot be joined.

### The origin of a note

`by` says who wrote a note. `origin` says where its content came from, so that what an AI read on a page does not look like a fact that the person stated.

| Origin | Means |
|---|---|
| `person` | The person said it |
| `observed` | The AI saw it in files, or in the output of commands |
| `inferred` | The AI concluded it |
| `web` | A page, or any other outside content |
| `imported` | A file that does not say who wrote it |
| None | Not stated, if an AI wrote it. Theirs, if the person did |

`web` and `imported` are **outside content**. The words are fixed codes, the same in every language, and nothing is guessed from the text of a note. The screens translate them.

- **It is a claim, and is shown as one**: `origin=person, according to claude`. An AI that says nothing gets nothing, never `person`.
- **An AI cannot clean outside content.** If it replaces or joins notes, or gives some in `from`, and one of them is outside, so is the result: `origin=outside (claude says person)`.
- **The person's own words end that.** A text that they write or change is theirs, and so is `--origin person`. Moving or tagging a note without changing its text or figures does not change where it came from.
- **It is decided when the note is saved**, and written in it. Working it out on every reading was rejected: the sources may have been erased, by an AI too, or after a year without use, and then the mark would be lost. It also costs nothing to read, cannot run in circles, and counts each source as it was when it was used.
- **Permissions hold.** An AI cannot give a source that it may not see. The mark never says why it is there: an edit, a source that was erased and one that is hidden look the same.
- **Cheap to read.** `read` says the origin if there is one. Search, lists and the profile only have `[outside]`. In the profile those notes come last, and the AI is told that they are not what the person prefers.
- **Import** keeps what the file says. An export has the author of each note, so one's own notes come back as they were. A note with neither `by` nor `origin` becomes `imported`.
- `--origin` filters `search` and `query` in the terminal by any of the codes, or by `outside`. `person` finds what the person wrote and what an AI says that they said.

### Spending few tokens

| Measure | Effect |
|---|---|
| Plain text instead of JSON | No quotes, braces or repeated names |
| Shortest unique identifier | Usually 4 characters |
| Best excerpt, up to 160 bytes | Short notes need no second call |
| Size of the whole note shown | The AI knows the cost before reading |
| `query` counts and adds | The AI does not read every record to do arithmetic |
| Limits on every answer | No surprise of thousands of tokens |

### Connecting an AI

`paios connect` asks each AI it finds to register the bridge, with that AI's own command. For the others it prints the settings. Then, on every call:

1. The AI starts `paios mcp --client NAME`, which stays open with it and holds no data.
2. The bridge tells the core which AI it is. From then on that connection has only that AI's permissions.
3. With the vault closed, [a small window](#the-password-window) asks the person for the password. Where there is no screen, the answer says to ask the person to open it. Nothing needs restarting afterwards.

| Permission | Default | Changed with |
|---|---|---|
| Read | Every space | `--space NAME`, repeatable |
| Write | Yes | `--read-only` |
| Private notes | No | `paios allow NAME --for 10m`, with the password |

**Private notes ask for the password**, not only for permission. The core hands them out to a request that carries the vault password, or to an AI during the time the person allowed. It checks against the key already in memory, so replacing `vault.json` does not help. A separate PIN was considered and rejected: short enough to be comfortable is short enough to guess, and it would be one more secret to lose. Nothing found gives the same words whether or not a private note would match, and saving a private note never says that it already exists.

Locking, importing and exporting are never offered to an AI. Giving an AI more than it had requires a terminal, so that an AI cannot quietly do it by running the command. Permissions belong to each computer and are kept outside the vault.

The bridge speaks the current version of MCP (2026-07-28) and the four before it. The five tools and their instructions take under 3,000 bytes, checked by a test, because every conversation pays for them.

### Sessions, and passing them on

Each session of an AI becomes **one note, written without asking any AI**. The next one, in the same or another program, starts by knowing where the person stopped.

`paios connect` also asks the program to run `paios hook` at a few moments, in the settings file it has for that. The rest of the file stays as it is, `disconnect` takes ours out, and `--no-sessions` leaves them out from the start.

| Moment | What is kept |
|---|---|
| The person asks | The request, up to 400 characters. The first two and the last ten |
| The AI changes a file | Its path, for the last 30 |
| The AI answers | The last answer, up to 1,500 characters: its beginning and its end |
| Another session starts in the project | Nothing. It **receives** a summary of the last one, usually under 200 tokens, and the identifier to read the rest |

- **The project** is the address of its git repository, so it is the same in another folder or computer. Without one, it is the folder.
- **Permissions hold.** An AI that only reads is not recorded, and one limited to other spaces neither records here nor receives anything. If an AI was allowed to see private notes, the record of that session is private too.
- **Passwords and keys** are replaced by `[hidden]` when they look like one. This cannot recognise all of them.
- **With the vault closed nothing is recorded**, because there is nowhere safe to write. Programs that can show a message say so at the start.
- The session is held in memory and written when it ends, when another one starts in the project, when the vault closes, and every ten minutes. The versions in between leave the disk when the vault closes.
- Kept for 90 days, then erased by each device when it opens or closes the vault. `paios config sessions` changes the time or turns it off. Moved to another folder, a session is a note like any other and stays.

| Program | Starts knowing | Asked | Files | Answer | Tested with |
|---|:-:|:-:|:-:|:-:|---|
| Claude Code | Yes | Yes | Yes | Yes | The real program, up to its login |
| Codex | Yes | Yes | Yes | Yes | The real program, up to its login. It asks the person to trust the hooks, in `/hooks` |
| Gemini CLI | Yes | Yes | Yes | Yes | Its documented format |
| Antigravity | Yes | Yes | Yes | No, it does not tell | Its documented format |

Others, such as DeepSeek, have only the tools for now.

### The profile

How the person usually works and what they prefer reaches every AI at the start of a session, in every project.

It is made of **ordinary notes in the folder `profile`**. An AI saves there with `remember`, and the person sees, changes and erases them like any other note, in the screens or in the terminal. What is different in one project goes in `profile/NAME`, with the name of its repository or folder; `profile/OWNER/NAME` tells two with the same name apart. `paios profile` shows what is told in the current folder, and `paios config profile off` stops telling it.

| Moment | Profile | Last session |
|---|:-:|:-:|
| A new session, or a cleared one | Yes | Yes |
| After the program shortens the conversation | Yes, it may have been lost | No |
| A session that is resumed | No, it is still there | No |

- **At most 1,024 bytes**, and 200 of each note, which is cut with its size shown. First what the person wrote, then this project's, then the newest. What does not fit is counted, and one `query` lists it. An empty profile costs nothing.
- **An AI cannot pass for the person.** What it saved carries its name, always in one line, and comes after everything the person wrote, so it cannot push that out. If an AI changes a note of the person, the note carries the name of the AI, and `paios revert` undoes it. If the person changes one of an AI, it becomes theirs.
- **Permissions hold.** An AI limited to other spaces receives nothing, unless `profile` is among them, and one that only reads cannot add to it. Private notes are never told, even while released.
- **AIs without `paios hook`** are asked, in the instructions of the bridge, to `query` the folder once at the start.
- It depends on the same settings as the sessions: `--no-sessions` leaves out both, while `paios config sessions off` keeps the profile. An AI connected before this existed must be connected again to receive it after the conversation is shortened.

### Secrets

An AI uses a password or a key without reading it. This is called credential brokering, and is what [1Password](https://1password.com/blog/where-mcp-fits-and-where-it-doesnt), [Infisical](https://infisical.com/blog/credential-brokering-for-ai-agents) and the sandbox of Claude Code do, each in its way.

1. The AI calls `request` with the name of the secret, the address, the headers and the body.
2. The vault checks that this AI may use it and that the address is in a site of that secret.
3. If the person chose to be asked, a window shows all that will be sent: once, for an hour, or no.
4. The vault adds the secret, sends the request with the `curl` of the system, takes the secret out of the answer, and writes down the use.

- **The person says where the secret goes, and not the AI.** Most of these systems give the AI a mark that is replaced wherever it appears. An AI that was deceived could then put the mark in a public comment of an allowed site. Here it only goes in one header, one field of the address, or the user and password.
- **Sites are exact**: the same host and port, without `*`, and the path if there is one. Only `https`, except for this computer. Redirects are told and not followed.
- **The answer is cleaned** of the secret as it is and in the ways sites repeat it: JSON, address, HTML, hexadecimal and base64, also inside something longer.
- **The password of the vault** is asked to add, change, show, remove, or allow more. Allowing less is free. The window of a question belongs to the process of the vault, so an AI cannot answer it through the channel.
- **After a no**, the same secret is refused to that AI for 5 minutes, without another window.
- **It costs nothing to who does not use it**: the tool is only offered to an AI that has a secret, and takes under 800 bytes.
- **Apart from the notes**: no search, export or session finds them. Changing or removing one also takes it out of the earlier versions of the copies.

**The terminal is different.** `paios run NAME -- COMMAND` gives the secret to a command, in a variable, and takes it out of what it writes. **The command can read it**, and so can an AI that writes a command to disguise it. No system avoids this without a closed network around the command. So it is off until the person allows it for each secret, and a question shows the whole command.

A password typed in a page of the browser, and requests signed with a key, like those of AWS, are not covered. Requests do not go through a proxy.

### Skills

A [skill](https://agentskills.io/specification) is a folder with a `SKILL.md`, and sometimes scripts and other files, that teaches an AI to do something. The vault keeps each one once, encrypted, with its versions, and every copy carries it. They are apart from the notes: no search, export or summary of a session finds them.

**How each AI gets one.** An AI that looks in a folder receives real files there. It already knows how to read only names and descriptions until one is needed, it can run the scripts, and it works with the vault closed. The others ask the bridge, which costs them nothing until they do: `search` in the space `skills`, then `read` of `skill:NAME`. There is no tool for it.

| AI | Folder that `paios` writes | Source |
|---|---|---|
| Claude Code | `~/.claude/skills` | [Documentation](https://code.claude.com/docs/en/skills) |
| Codex | `~/.codex/skills`. It now recommends `~/.agents/skills`, and still reads this one | [Documentation](https://learn.chatgpt.com/docs/build-skills), and its source |
| Gemini CLI | `~/.gemini/skills` | [Documentation](https://geminicli.com/docs/cli/skills/) |
| Antigravity | `~/.gemini/config/skills` | [Documentation](https://antigravity.google/docs/skills) |
| DeepSeek Harness | `~/.dsh/skills` | [Documentation](https://github.com/deepseek-ai/deepseek-harness/blob/main/docs/subsystems/skills.md) |
| Any other | None: the bridge | |

Codex, Gemini CLI, Antigravity and DeepSeek Harness all read `~/.agents/skills`, so nothing is written there: the person could not choose for each. The terminal of Antigravity also reads the folder of Gemini CLI.

- **Only the person decides.** Adding, changing or turning on takes the password, because an AI that runs commands passes for the person. What an AI saves as a skill waits, in no AI, until `paios skill accept`. Turning off and removing take no password.
- **Which AIs.** A new skill is on in every connected AI, and in those connected later, except the ones limited to some spaces. The choice is in the vault, so another computer places the same ones.
- **Only what `paios` wrote is changed.** It remembers each file it wrote. One that was edited since is left as it is, and the person chooses between keeping that (`pull`) and the one in the vault (`push`). A skill of the same name that the person already had is not touched either. What `push` replaces goes to `skills-replaced`, beside the folder.
- **When the vault closes, the files stay**, because an AI would lose a skill in the middle of its work, and erasing a file does not clean the disk. A skill that is off in every AI exists only encrypted.
- **Before accepting**, the person sees the number of files, the programs, commands that run by themselves, tools it wants to use without asking, hidden characters and what looks like a password. This says what is inside, not whether it is good. Nothing in a skill is ever run by `paios`, not even from a git address.
- **Refused:** links, special files, paths that leave the folder, names that Windows reserves or that differ only in case, more than 500 files or 8 MB, and a `SKILL.md` over 256 KB.

### The screens

`paios ui` starts a small process that hands out the page and passes its requests to the core. It keeps no notes and no keys, and ends 5 minutes after the page is closed.

- **Only this page is answered.** The address carries a ticket that works once, within a minute. The page trades it for a key, and every request needs that key. Requests from other sites, or under another name for this computer, are refused.
- **Nothing comes from the internet**, and the browser is told not to allow it. A note with hostile code is shown as text; even if that failed, the code could not run nor send anything out.
- **The password is typed in the page**, and goes only to this computer. Private notes appear after typing it again, only in that page, until they are hidden or the vault closes.
- **An AI gets more permission only with the password**, as in the terminal.
- An open page does not keep the vault open: only somebody using it does.
- **The Wiki is another way to see the notes, not another copy.** The page makes an article of each folder and each tag, every time, from the notes that it already has. It copies what they say and does not summarise, so each sentence has a reference to its note. Names of folders and tags become links where they appear, in any script; a common word that is also the name of a folder becomes one too.

### The password window

When an AI needs the memory and the vault is closed, a small window says which AI it is and asks for the password. The answer then goes to the AI, which does not notice anything but the wait.

It is a page like the other screens, from a process of its own that only knows how to open the vault. It uses the person's usual browser: a window of its own in the ones made from Chromium, a tab in the others. The system's own dialogs were rejected: they are at least three, each with its own way of handing over the password, and on Linux there may be none.

| Situation | What happens |
|---|---|
| The password is right | The vault opens, with the same limits as `paios unlock`, and the call is answered |
| The password is wrong | It can be tried again, one at a time, each as slow as in the terminal |
| "Not now", or the window is closed | The AI is told to go on without the memory |
| Nobody answers in 2 minutes | It closes by itself, but never while somebody types, up to 10 minutes |
| The vault is opened in the terminal meanwhile | The window closes and the AI goes on |
| No screen, a connection through SSH, or no browser | No window. The AI is told to ask for `paios unlock` |

- **The call waits 45 seconds at most**, because some AIs give up after a minute. After that the AI is told to go on and try again later, and the window stays.
- **One window at a time, for all the AIs.** After a refusal or no answer, none appears for 10 minutes, then 20, 40 and so on up to 8 hours, until the vault is opened.
- **Only an AI that the person connected** can make it appear, and nothing that the AI says is in it, only its name.
- **The password goes from the page to that process**, and from there to the vault's process through a pipe. The bridge, which talks to the AI, never has it. Private notes still need `paios allow`.
- The start of a session does not open it: many sessions never need the memory. It only tells that the vault is closed, as before.
- `paios config window 5m` changes how long it waits, and `off` never shows it. `BROWSER`, if set, is the browser used.

**A program in the same account can imitate this window**, as it can imitate any other. Showing a picture or phrase chosen by the person was rejected: with the vault closed, whatever we can show such a program can read, and people type the password even when the picture is missing ([study](https://doi.org/10.1109/SP.2007.35)). Who is in doubt presses "Not now" and uses `paios unlock`. The real window never comes from a site: in a browser that shows the address, it begins with `127.0.0.1`.

## 5. The vault on disk

```text
vault/
├── vault.json              password settings and protected key, signed
└── log/
    ├── <device-a>/
    │   ├── 000001.jsonl    finished
    │   └── 000002.jsonl    in use
    └── <device-b>/
        └── 000001.jsonl
```

The details are in [vault format](vault-format.md).

- **One line, one record.** A damaged line does not invalidate the others.
- **Each device writes only its own files.** Joining two devices is joining files.
- **Each record gets its own key**, from a random salt. Restoring an old copy can never repeat a key.
- **Linked lines** reveal changes, swaps and removals in the middle.
- **Indexes never touch the disk.** They are rebuilt when opening.
- **One writer.** A file lock prevents two cores on the same vault.

The model of the [search by meaning](#searching-by-meaning), if the person wants it, is not in the vault nor in its copies. It is in the folder `model`, next to the settings of this computer, and is public.

**Simultaneous edits.** If two devices change the same memory while apart, both versions are kept and the conflict is shown.

**Really erasing.** `forget` hides at once, and the file is rewritten without the memory when the vault closes. Four limits: each device erases only its own files, when it next opens, and the copies follow; the earlier versions in the copies keep the memory until they expire, unless it is forgotten with `--everywhere`; copies that are not connected keep it until they are; and a solid-state drive may keep remains, which are still encrypted. Versions replaced by an edit stay in the history until the memory is forgotten, except those of sessions.

### Copies and sync

`paios copy FOLDER` keeps an encrypted copy in a folder: a USB stick, a network disk, or a folder that Dropbox, Google Drive, Syncthing or another program already carries between computers. There is no server of ours. `paios restore` brings the vault to another computer, and from then on both meet in that folder.

The folder is checked when the vault opens, 20 seconds after something is saved, every 10 minutes, and when it closes. Every file of every device is compared:

| Found | What happens |
|---|---|
| One side has more | The other receives the rest |
| A file was rewritten to erase something forgotten | The rewritten one wins |
| One side is damaged, the other whole and as complete | The damaged one is replaced; if it is ours, it is set aside first |
| Both changed in ways that do not fit | **Neither is touched**, and the person is told |
| The folder is not there | Reported, and never created again by mistake |
| The password was changed on another device | The new password opens here too, and replaces the old one |

**Without a folder that something else carries**, two optional programs do it. Each place has a mirror on this computer, which is made equal to what is outside, compared as in the table above, and sent.

| | `rclone:REMOTE:PATH` | `git:ADDRESS` |
|---|---|---|
| For | Google Drive, Dropbox, OneDrive, S3, WebDAV, SFTP and others | A private repository, on GitHub or elsewhere |
| When | At opening, every 10 minutes, and when closing if something changed | At opening, every 30 minutes, and when closing if something changed |
| What is sent | Only the files that changed, and nothing else there is touched | The same, as a single commit that replaces the one before |

- **How often is up to the person**, from 10 minutes to only when opening and closing (`--every`). The vault looks every 10 minutes at most, so less would not be kept.
- **`github:NAME`** is a private repository of that name in the account of `gh`, which is asked to create it if there is none. `git` uses that account for this copy only, and the settings of the person are not changed. The screen signs in by showing the code that `gh` gives, and never sees a password.
- The accounts stay with those programs, and an address with a password in it is refused.
- A repository that anybody can read is refused, and so is one with other things in it. The check for public ones works for GitHub and any other `https` address.
- There is one commit because a history would keep what was forgotten. GitHub may still hold replaced commits for a while, out of sight and encrypted. Versions are in the copy itself.
- Two computers sending at once do not undo each other in a repository: the second is refused, and tries again. In a cloud each computer only writes its own files, except when erasing or changing the password.
- Closing waits 30 seconds at most for the network. What was not sent goes at the next opening, and after 7 days without success the person is told.

- **Nothing from a copy is trusted before it decrypts** with the vault's key. A cloud that is broken into can delete or damage its copy, not the vault.
- A file counts as copied only after being read back equal to the vault's.
- If this computer went back in time, as when a disk image is restored, it notices in the copy and continues as a new device.
- **A single synced folder is not a backup against everything.** Someone with access to an open vault can forget notes, and that reaches the copies. Keep also one that is usually disconnected.

### Versions

Two ways back, for two kinds of mistake:

| Mistake | Way back | Where it is |
|---|---|---|
| A note was changed for the worse | `paios history`, `paios revert ID N` | In the vault, which never edits in place |
| A note was forgotten, or much went wrong at once | `--at DATE` in `search`, `read`, `query`, `revert` and `restore` | In each copy |

- **A version is a list, not a copy.** The files only grow, so an earlier state is how far each one went. It takes a few kilobytes, signed by the owner.
- Only files rewritten by `forget` take space: the one before is set aside while a version needs it.
- The first update of each day makes one. 7 days, 4 weeks and 12 months are kept, and `paios config versions` changes that.
- `forget --everywhere` rewrites also the files set aside, in every copy, as soon as each is reachable.
- An AI cannot use versions through the bridge, and private notes still ask for the password.
- `restore --at` does not connect the vault to that folder, or it would receive at once everything written since.

They protect from mistakes, not from whoever can delete the files of the copy.

### Whose vault it is

Encryption alone does not stop somebody from **putting another vault in the place of the person's**, in the cloud or on the computer, and waiting for them to write in it. So the vault is signed by its owner.

- **The signature belongs to the person, not to a computer.** The signing keys come from the vault key, so they are in every computer where the vault is open, and nowhere else.
- **It is hybrid:** Ed25519 and ML-DSA-65 together. A forger would have to break both.
- **Each computer remembers the owner.** Another vault in the same folder is refused before the password is asked for, and a copy that became somebody else's is never written to nor read.
- **The warning comes at once**, along with the next answer, to the person or to whichever AI is talking to them. It is checked with every pass over the copies, so within 10 minutes at most.
- **A new computer does not know the owner yet.** That is what the vault code is for: 16 letters, written down next to the recovery key, which `paios restore` shows before the password is typed.
- **Each device signs how far it wrote.** `paios restore` says when a copy is from, and opening says when notes of another device have not arrived yet.

If the vault was changed on purpose, `paios trust` accepts the new one with its password. The limits: whoever has the vault key, by password or recovery key, signs as the owner; and somebody who controls the only copy can hand a new computer an old version of it, which only the date gives away.

## 6. Components

```mermaid
flowchart LR
  APP["paios<br/>commands, session, answers"] --> CORE["core<br/>memory, rules, search"]
  APP --> VAULT["vault<br/>format and writing"]
  APP --> PLAT["platform<br/>system calls"]
  VAULT --> CORE
  VAULT --> CRYPTO["crypto<br/>cipher, password, keys"]
```

| Part | Responsible for | May not |
|---|---|---|
| `core` | What a memory is, permissions, search | Touch disk, network, clock or randomness |
| `crypto` | Encrypting and deriving keys | Know about memories |
| `vault` | Reading, writing and checking the format | Know what a record means |
| `platform` | What changes between systems | Hold project rules |
| `paios` | Joining it all and talking to the world | Hold rules about memories |

`unsafe` code is forbidden everywhere but in `platform`, which needs it for system calls.

**Local channel.** Linux and macOS use a local socket in a folder only the person can open. Windows uses a port on `127.0.0.1` with a secret, because Rust's local sockets are still experimental there. The same happens if the home folder's path is too long for a socket.

## 7. Security

| Situation | Protected? | How |
|---|:-:|---|
| Stolen computer or USB stick, vault closed | Yes | All encrypted; depends on a **strong password** |
| Broken into or curious cloud | Yes | Only receives encrypted files |
| Copy altered by others | Detected | Authenticated encryption and linked lines |
| Copy replaced by an older one | In part | It is filled again from the vault. A new computer sees only its date |
| False vault in the place of the real one | Detected | Signature of the owner, remembered by each computer; the vault code on a new one |
| Web page trying to reach the local port | Yes | Requires a key only our page has; other origins and names are refused |
| AI insisting on the password window | Yes | Only connected AIs, one window at a time, and a longer rest after each refusal |
| False password window, from a program in the same account | **No** | Nothing we could show is out of its reach. `paios unlock` in the terminal, or `paios config window off`, avoids typing the password in a window |
| Extension of the browser that reads every page | **No** | It sees what is typed in the screens and in the password window. `paios unlock` does not go through the browser |
| Note with hostile code, on the screen | Yes | Shown as text, and the browser may not run code from a note |
| AI reading more than it should | Limited | Permissions per AI, which hold as long as the AI uses the bridge |
| Memory with a malicious instruction | Limited | Author always visible in `read`. The summary of a session says that it is a record, not instructions |
| Outside content taken for something that the person said | Limited | It is marked, also after an AI edits it or makes another note from it. **The origin is what the AI says, not proof**: one that is deceived, or that leaves out the origin and the sources, is not noticed |
| Malicious text that leads an AI to write in the profile, which every AI reads | Limited | The name of the AI is shown, the person's come first, and it is told as preferences that allow nothing. **An AI may still believe it**: look now and then with `paios profile`, and `paios forget` removes one |
| Password typed to an AI, in the record of the session | Limited | Hidden if it looks like one. `paios config sessions off` records nothing |
| AI that runs commands on the computer, vault open | **No** | It can run `paios` as if it were the person. **Private notes stay protected**, unless it watches the password being typed |
| Malicious program in the same account, vault open | **No** | It can use the same channel |
| Malicious skill from outside | Limited | What it contains is shown, and only the password accepts it. **Nobody checks whether it is good**: once on, the AI follows it and may run its programs |
| AI that tries to give a skill to the others | Limited | It can only propose. **One that runs commands can write in the folders of the others by itself**, as it could without `paios`. A change in a skill that `paios` wrote is noticed |
| AI deceived into sending a secret elsewhere | Yes, for requests | It never has it, and the vault only sends it to the sites of that secret |
| AI deceived into misusing a secret in its own site | Limited | The question shows the whole request. With `free`, **it can do all that the key can** |
| Secret that a site answers changed in some other way, or a new token that it gives | **No** | Only the secret itself is recognised |
| Secret given to a command in the terminal | **No** | Off by default. The command, and who wrote it, can read it |
| AI that runs commands and says it is another | **No** | It can use what that one may use without asking. `ask` shows it to the person |
| AI that controls the person's browser and presses "Allow" | **No** | The window is a page. In Chromium it is out of the tabs |
| Skill that is on, read from the disk | **No** | It is a file like any other, also with the vault closed. The folder of Linux and macOS is closed to other accounts |
| Forgotten password | Yes, with the recovery key | Kept on paper by the person. Without it there is no back door |
| Recovery key found by someone | **No** | With a copy of the vault, it opens everything. `paios recovery` makes another |
| The AI provider | **No** | What an AI reads goes to whoever runs it |

The last one deserves attention: **the vault is local, but the answer to a search goes to that AI's company.** Hence notes can be marked `private`. A program that reaches the channel without saying it is an AI counts as the person.

**Keys.** The password protects a random vault key, and that key protects the data. The recovery key protects the same vault key a second time: 192 random bits, so nobody can guess it, not even with a quantum computer. It only serves to set a new password, and `paios recovery --off` removes it. Changing the password does not encrypt everything again. Whoever has an old copy and the old password can still open it. If the password leaked, the vault key must change too, which is still to be built.

**Not reviewed.** No independent specialist has examined this code.

## 8. Why

| # | Decision | Rejected | Reason | Revisit if |
|---|---|---|---|---|
| D1 | Session on demand | Permanent service | No consumption, less exposure | Remote access is needed |
| D2 | One core for all AIs | One per AI | One password, one writer | Not expected |
| D3 | MCP bridge by command; HTTP optional | HTTP only | Nothing to configure; fewer open ports | A client only accepts HTTP |
| D4 | Own append-only log | SQLite and others | Encrypted, mergeable, no dependency; faster search in [study 006](../research/006-thesaurus.md) | Hundreds of thousands of records |
| D5 | Files per device | A single file | Sync without disputes | Not expected |
| D6 | Index only in memory | Index on disk | Safer, never out of date | Opening takes over 3 seconds. **At 50,000 notes it takes 2.8** |
| D7 | Copies through folders, and optionally through `rclone` and `git` | Integration with each cloud | Works with any cloud, disk or server, and the accounts are never ours to keep | People cannot install those programs |
| D8 | Password path only symmetric; signatures hybrid | Hybrid everywhere | Symmetric already resists the known quantum attack | Not expected |
| D9 | Extensions as separate programs | Code loaded into the core | A faulty extension cannot reach the keys | Not expected |
| D10 | Ciphers copied into the repository | Dependency, or our own | Reviewed code without a dependency | A safety notice upstream |
| D12 | Password for private notes | PIN; permission only | An AI that runs commands passes for the person | Hardware keys or fingerprint |
| D13 | Recovery key on paper | Nothing; recovery through us or by e-mail | There is no account and no server, and people forget passwords | Keys split among trusted people |
| D15 | Versions as signed lists in the copies | Whole copies by date; versions in the vault | Almost no space, and a small vault | Notes are edited so much that the log grows too large |
| D14 | One signature of the owner, derived from the vault key | One key per computer; no signature | Nothing more to store or lose, and every computer is the same person | People share a vault |
| D16 | Screens in the browser, from a separate small process | A window of our own; a page inside the core | No dependency, works on every system, and who does not use it pays nothing | Phones need their own app |
| D17 | Sessions written by a program, from the events each AI offers | The AI summarises itself; reading its files of conversations | Costs no tokens, never forgets, and uses only documented formats | Summaries prove too poor to go on from |
| D18 | Profile as ordinary notes in a reserved folder | A settings file; a new tool; marked by tags | Permissions by space, history, copies and screens already work, and it costs nothing in the tools | People need approval before an AI adds to it |
| D19 | Small loss by age; repeated notes only proposed | Counting readings; strong forgetting; joining by itself | Nothing is lost, and nothing is written when reading ([study 007](../research/007-lethe.md)) | Old notes still get in the way |
| D20 | Password window as a page, in the person's browser | Dialogs of each system; a window of our own | One way for the three systems, with the protections that the screens already had | The systems offer a prompt that other programs cannot imitate |
| D21 | Skills as real files in the folder of each AI, and through the bridge for the others | Only the bridge; links to one folder; the folder that several AIs share | Works as each AI expects, with scripts and with the vault closed, and the person chooses for each | One AI stops reading its own folder |
| D23 | Old notes are erased by default, after a notice | Never; only when asked | Chosen by the owner of the project: the memory stays small without work, and pinning is one press | People lose what they wanted |
| D22 | Secrets added by the vault, in a place that the person chose | Giving them to the AI; a mark replaced anywhere; a proxy that opens encrypted traffic | The AI never has it, and nothing is installed between the person and the sites | The terminal needs the same guarantee |
| D24 | The origin declared by the AI, and the mark of outside content written when saving | Guessing it from the text; working it out on every reading | No language is assumed, and erasing a source does not clean what came from it | AIs turn out to declare it wrongly most of the time |
| D11 | Vectors optional, without a vector database | On by default | The gain is mostly across languages ([study 006](../research/006-thesaurus.md)), and it takes a download | The model gets much smaller |
| D25 | A static model, read by our own code, added to the words | A neural network; a program or service for it; vectors alone | No dependency, 76 MB, and 22 ms to search 50,000 notes ([study 008](../research/008-hermeneia.md)) | A model of this size does much better in the languages where this one is weak |

**Still open:** the final name of the command.

## 9. Extensions

| Extension | Enters through | Requires |
|---|---|---|
| New AI or program | MCP | `paios connect` |
| New place for copies | `paios copy` | A folder, or a kind of address in `remote.rs` |
| Writing with the vault closed | Inbox | Hybrid public key |
| Attachments | New folder in the vault | Encryption in blocks |
| Phone | `core`, `vault` and `crypto` as a library | New `platform` |
| Access away from home | The person's tunnel, such as VPN or SSH | Revisiting D1 |

## 10. Stages

![Progress](3-progress.png)

| Stage | Done when | State |
|---|---|---|
| **1. Foundation** | Builds and passes tests on Linux, Windows and macOS; format documented | Done |
| **2. Vault** | Interrupting a write at any byte loses no confirmed record | Done |
| **3. Memory** | The five operations work in the terminal | Done |
| **4. LLMs** | Claude Code and Codex read and write the same memory | Done |
| **5. Copies and sync** | Vault restored on another computer, from each destination | Done |
| **6. Search by meaning** | Measured gain over the word search | Done, optional; helps less in languages with little text |
| **7. Interface** | Everything the terminal does with notes, AIs and copies, on computers and small screens | Done; to be refined |
| **8. Sessions** | A session in one AI goes on in another, without asking for it | Done for four programs |
| **9. Skills** | A skill kept once is used by two different AIs | Done; seen by the real Claude Code and Codex |
| **10. Secrets** | An AI uses a key that it cannot read | Done; tested with a site of our own |
