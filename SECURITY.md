# Security

**No independent specialist has reviewed this code.** Reports are very welcome.

## Report a problem

**[Open a private report](https://github.com/Victor-Alves0/Personal-AI-OS/security/advisories/new).** Only the maintainers can see it. Please do not open a public issue or pull request.

Say what somebody could do, how to repeat it, and the version and system. Use a new vault with invented notes: **never send your vault, your password or your recovery key**, not even in private.

This is a small project with no fixed time to answer and no paid rewards. The report stays private until there is a fix, and you are credited in the advisory if you wish.

## Versions

Only the newest code of `main` receives fixes. This will change after the first release.

## What counts

The [security table](docs/architecture/README.md#7-security) says what is protected, what is not, and how. The [vault format](docs/architecture/vault-format.md) describes every cryptographic step.

Examples of what to report:

- Reading or changing a vault without its password or recovery key.
- A copy or a false vault that is accepted when it should be refused.
- An AI that gets more through the bridge than it was allowed, or any way to read private notes without the password.
- A website, or a note with hostile text, that reaches the vault through `paios ui`.
- Notes, keys or passwords left readable on disk, in the copies or in messages.
- A mistake in how the [copied ciphers](crates/crypto/src/vendor/README.md) were edited or are used. If the original project has it too, tell them as well.

Already known, and not a new problem:

- While the vault is open, a program of the same user can use it as the person does. Private notes still ask for the password.
- What an AI reads goes to the company that runs it.
- The record of a session hides only what looks like a password or a key.
- Whoever has the recovery key and a copy of the vault can read everything.
- An old copy still opens with the old password. Changing the vault key itself is not built yet.
