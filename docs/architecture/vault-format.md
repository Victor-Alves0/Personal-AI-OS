# Vault format, version 2

Everything needed to read a vault without this program.

```text
vault/
├── vault.json               password settings and the protected vault key
└── log/
    └── <device>/            16 hexadecimal digits
        ├── 000001.jsonl     finished
        ├── 000002.jsonl     in use
        └── seal.json        how far this device has written, signed
```

Binary values are base64, standard alphabet, **without padding**. Integers inside cryptographic inputs are little-endian.

## Primitives

- `H(key, data, n)`: BLAKE2b with an `n`-byte digest, keyed when `key` is given (RFC 7693).
- `seal(key, salt, context, text)`: ChaCha20-Poly1305 (RFC 8439) with key `H(key, salt, 32)`, a nonce of 12 zeros and `context` as associated data. `salt` is 24 random bytes, new every time, so each derived key encrypts one thing only. The result is the ciphertext followed by the 16-byte tag.
- `sign(purpose, text)`: Ed25519 (RFC 8032) and ML-DSA-65 (FIPS 204, with the context `paios owner 1`), one after the other, both over `"paios owner 1" ‖ 0 ‖ purpose ‖ 0 ‖ H(public keys, 64) ‖ H(text, 64)`. **Valid only if both are.**

## `vault.json`

```json
{"format":2,"vault":"<32 hex>","cipher":"blake2b-chacha20poly1305",
 "password":{"algorithm":"argon2id","memory_kib":262144,"passes":3,"lanes":4,
             "salt":"…","seal":"…","key":"…"},
 "recovery":{"seal":"…","key":"…"},
 "signature":{"algorithm":"ed25519+ml-dsa-65","owner":"…","value":"…"}}
```

1. `lock = Argon2id(password, salt)`, version 0x13, 32 bytes, with the settings shown.
2. `vault key = open(lock, seal, context, key)`, where `context` is the text `paios vault 2 <vault> argon2id <memory_kib> <passes> <lanes>`.
3. `records key = H(vault key, "records", 32)`.

Changing any of these fields makes step 2 fail. Changing the password rewrites only this file.

After the first change of password or recovery key there is also `"rev":n`, the number of changes, and the context ends with a space and that number. Between two copies, the greater is the newer.

### Recovery key

The field `recovery` is optional. On paper it is 40 letters of `0123456789ABCDEFGHJKMNPQRSTVWXYZ`, in groups of five: 24 random bytes, and the first byte of `H(secret, 32)` to catch mistakes. `O` reads as `0`, `I` and `L` as `1`.

- `lock = H(secret, "recovery", 32)`
- `vault key = open(lock, seal, "paios recovery 1 <vault>", key)`

### Signature of the owner

- The signing keys are not stored. Their 32-byte seeds are `H(vault key, "owner ed25519", 32)` and `H(vault key, "owner ml-dsa-65", 32)`, so they belong to the vault, not to a computer, and a new password does not change them.
- `owner` is the Ed25519 public key followed by the ML-DSA-65 one: 32 + 1952 bytes. `value` is the two signatures: 64 + 3309 bytes.
- `signature` is always the last field. What is signed, with the purpose `vault.json`, is the same text without it, with no spaces and no line break.
- The **vault code** that people compare is `H(owner, 10)` in 16 letters of the alphabet above.

Each computer keeps, outside the vault, the owner it knows for each folder. A vault signed by another owner is refused before asking for the password.

**Without `vault.json`, not even the right password opens the vault.** Every copy must include it.

## Log files

The first line identifies the file and is not encrypted:

```json
{"paios":2,"vault":"<32 hex>","device":"<16 hex>","segment":1,"cipher":"blake2b-chacha20poly1305"}
```

When a file is rewritten to leave out what was forgotten, `"rev":n` comes last in this line and grows by one. Between two healthy copies of a file, the greater `rev` is the newer; with the same `rev`, the longer.

Each following line is a record:

```json
{"n":12,"s":"<salt>","d":"<sealed>"}
```

- `n` grows within a device, across files. Gaps are allowed: they are erased records.
- `d = seal(records key, s, context, previous ‖ content)`.
- `context = H(first line without the line break, 32) ‖ n` as 8 bytes. A record moved to another file or position does not open.
- `previous` is the tag of the record before it in the same file, or 16 zeros. It reveals removed records.

## Seals

```json
{"paios":2,"vault":"<32 hex>","device":"<16 hex>","last":12,"at":1798761600,"signature":{…}}
```

Each device signs, with the purpose `seal.json`, the number of its last record still in the files and when. Between two valid seals, the one with the later `at` wins. Fewer records than `last` means that the copy is incomplete. An old copy is complete in itself, and only its date shows that it is old.

## Versions, in the copies

```text
copy/
├── vault.json, log/         the same as the vault
└── versions/
    ├── 2027-01-01.json      how far each file went on that day, signed
    └── files/               files as they were before being rewritten
        └── <device>-<number>-<rev>.jsonl
```

```json
{"paios":2,"vault":"<32 hex>","day":"2027-01-01","files":[["<device>",1,0,12]],"signature":{…}}
```

Each item of `files` has device, file number, `rev` and last record. The purpose of the signature is `version`. To go back, take each file with that `rev`, from `log/` or from `files/`, and discard the records after the last. A file set aside may lack its last records: they were erased from everywhere.

## Content

```json
{"clock":7,"at":1798761600,"by":"owner","put":"<id>","replaces":["<device>-<n>"],
 "text":"…","space":"…","tags":["…"],"data":{"amount":12.5},"until":1830297600,"private":true,"from":["<id>"],
 "origin":"inferred","outside":true,
 "files":[{"name":"contract.pdf","type":"application/pdf","size":1234,"object":"<device>-<object>","digest":"…"}]}
{"clock":8,"at":1798761700,"by":"owner","forget":"<id>","everywhere":true}
{"clock":9,"at":1798761800,"by":"owner","folder":"work/house","icon":"house","color":"#3db4ff"}
{"clock":10,"at":1798761900,"by":"owner","skill":"<id>","replaces":["<device>-<n>"],"waiting":true,
 "files":[{"path":"SKILL.md","text":"…"},{"path":"assets/logo.png","base64":"…"}]}
{"clock":11,"at":1798762000,"by":"owner","use":"fill-forms","ais":{"claude":true,"codex":false},"rest":true}
```

- `id`: 80 random bits in 16 characters of `0123456789abcdefghjkmnpqrstvwxyz`.
- `clock`: one more than the greatest this device had seen. Events apply in the order `clock`, device, `n`.
- `replaces`: the versions this one takes the place of. Two versions that do not replace each other are a **conflict**, and both are kept.
- `space`: the folder. `/` separates folders inside folders, and permission for one includes those inside it.
- `from`: the notes that led to this one.
- `origin`: where the content came from, as the author in `by` says: `person`, `observed`, `inferred`, `web` or `imported`. Fixed codes, in every language. Without it, not stated. It is not proof.
- `outside`: an AI made this version from a note that was outside content, by replacing it or through `from`. Left out if `origin` is already `web` or `imported`. Whoever writes it decides it, from the notes as they are then, because they may be erased later.
- `files`: the files of the note, in order, up to 10,000. `name` has up to 255 bytes, without control characters, `/` or `\`, and is not `.` or `..`. `type` is the MIME type, `size` is in bytes, `object` says where the content is (16 and 32 hexadecimal digits), and `digest` is 32 bytes that prove it. A note may have only files, with an empty `text`. Names do not repeat in a note, ignoring upper and lower case.
- A note cites an object of another device only if an earlier version of the same note did. Any other note takes its own copy first, so the device that wrote an object may erase it when its own notes no longer need it.
- `folder`: the look of a folder; the last one wins. With `gone`, an empty folder is removed. Folders need no record to exist.
- `forget` is final, and wins over edits made elsewhere. With `everywhere`, the note must leave the files set aside too.
- `skill`: a whole skill, whose name and description are in the header of `SKILL.md`. With `waiting`, an AI proposed it and the person has not accepted it. `replaces` and `forget` work as for notes. At most 8 MB and 500 files, so that it fits in one record.
- `use`: which AIs have the skill of this name; the last one wins. `rest` is for the AIs not listed. Without this record, none has it.
- Dates are seconds since 1970, in UTC. Empty fields are left out.
- `secret`: a password or key, with its `name`, `value`, `how` it goes in a request (`Authorization: Bearer {}`, `?key` or `user:NAME`), the `sites` that may receive it, the variable `env` for the terminal, what it is `about`, and the `ais` that may use it: `true` is without asking. The last one for each identifier wins. A new value or place is a new identifier, and the old one is forgotten `everywhere`.
- `choice`: what the person decided for all their computers, in `value`. The last one for each name wins. There is one: `erase`, `365d` or `off`, after how long an unused note is erased.
- `seen`: identifiers, separated by commas, of notes that were used at this time. Written for a note only if its last use is more than 30 days old.
- `mark`: how the person wants the note with this identifier to be treated: `pinned` never counts as old, and `locked` takes no change. The last one wins.
- `used`: what an AI did with the secret of this name, in `what` and `result`. Kept for 90 days.
- A record with an unknown field or of an unknown kind is reported and skipped, never rewritten. A program from before the skills opens the vault and keeps them.
- **`origin`, `outside` and the `files` of a note are newer than `paios` 0.1.0.** That version refuses a record that has them: it opens the vault, warns about each one, keeps it, and **does not show the note**. If the record was an edit, it shows the version before, and editing that one there makes a conflict. It cannot forget a note that it does not see. Records without these fields are the same as before, in both directions. So every computer should have the newer program.

## Reading after an accident

| Found | Meaning | What to do |
|---|---|---|
| Last line without a line break | Power cut in a write never confirmed | Discard it |
| Whole line that does not open | Damage or tampering | Report it, read the others, never erase it |
| A number missing among the files | Lost file | Report it |
| `vault.json` without a valid signature | Damage or tampering | Take it from a copy. The password still proves the key |
| `vault.json` with the signature of another owner | It is not this vault | Do not use it, nor write in it |
| Less than this device once wrote | An older copy was restored | Continue as a **new device** |

## What an encrypted vault still reveals

How many records exist, their sizes, how many devices there are, and the dates of the files.
