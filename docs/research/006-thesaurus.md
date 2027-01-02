# 006 · Thesaurus: which database, and do vectors fit?

**January 1, 2027** · Experiment

*Thesaurus is Greek for treasury: the place where valuable things are kept.*

## Summary

**Question.** What should store and search personal memories, given zero external dependencies, encryption at rest and low cost? Do embeddings and a vector database belong in it?

**Method.** We built the store described in the [architecture](../architecture/README.md) and compared it with SQLite on 50,000 real texts. We compared search by words, by vectors and by both on public collections in five languages.

**Results.** Our search had a better score than SQLite's in all five languages and took 2 ms against 25 ms. Vectors alone scored worse than our word search in all five. Their real gain was **across languages**: asking in one and finding a text in another.

**Conclusion.** Keep the append-only encrypted log with an index in memory. Add vectors later as an **optional** part, for search across languages. **No vector database is needed** at this size.

## 1. Options for the database

| Option | For | Against, for this project |
|---|---|---|
| **Own log + index in memory** | No dependency; encrypted by design; merges between devices by copying files | We must prove that it loses nothing; opening takes time |
| SQLite | The most tested of all; search included | C library; no encryption in the standard version; one file changed by two devices cannot be merged |
| redb, fjall and other Rust stores | Safe writes, pure Rust | External dependencies; no encryption or text search |
| LanceDB, Qdrant and other vector stores | Millions of vectors | Large dependencies for a problem we do not have |

"Zero dependencies" already excludes the last three. The experiment asks another question: **what do we lose by that choice?**

## 2. Performance

50,000 texts (39.8 MB) in English, German, Spanish, Japanese and Arabic, from NanoBEIR [1]. 500 questions, five results each. Laptop with 4 logical processors, Linux, Btrfs.

| | Ours, encrypted | SQLite FTS5, not encrypted |
|---|--:|--:|
| Search, median | **2.1 ms** | 24.8 ms |
| Search, 95th percentile | **4.7 ms** | 75.5 ms |
| First search after opening | 167 ms | not measured |
| Save with disk confirmation, median | 4 to 15 ms | 17 ms |
| Import everything | 8.0 s | 6.9 s |
| On disk | 63 MB | 72 MB |
| Open | 2.8 s | not measured; builds nothing |
| Memory in use | 241 MB | not measured |
| Processor while idle | none measurable | does not apply |

SQLite has no index to rebuild when opening, and ours does. That is the price of keeping the index only in memory, where it never touches the disk in readable form. With few notes, opening takes about as long as the password protection: 0.8 s.

Saving varied between rounds (medians of 4 and 15 ms), so read it as "similar to SQLite".

### Goals of the architecture

| Goal | Result |
|---|---|
| H12. Password protection with 256 MiB under 1 s | **Met**: 0.8 s |
| H19. Open 50,000 notes under 3 s | **Met, barely**: 2.8 s |
| H20. Under 300 MB of memory | **Met**: 241 MB, peak of 258 MB |
| H21. Save under 50 ms at the 95th percentile | **Met**: 18.5 ms in the worst round |

## 3. Quality

nDCG@10, from 0 to 1, higher is better: rewards putting the right texts first. Average of five collections (MS MARCO, NQ, FiQA, HotpotQA, SciFact), 50 questions each.

| | English | German | Spanish | Japanese | Arabic |
|---|--:|--:|--:|--:|--:|
| **Ours** (words + similar spelling) | **0.598** | 0.460 | **0.507** | 0.469 | **0.427** |
| SQLite FTS5, words | 0.574 | 0.436 | 0.478 | 0.087 | 0.405 |
| SQLite FTS5, trigrams | 0.562 | 0.446 | 0.482 | 0.112 | 0.416 |
| Vectors alone | 0.458 | 0.405 | 0.397 | 0.415 | 0.362 |
| Ours + vectors, weight 0.35 | 0.571 | **0.471** | 0.488 | **0.497** | 0.419 |

Two choices explain the first line:

- **Similar words** are found by comparing trigrams of the *vocabulary*, not of every text. It tolerates typos and inflections at little cost.
- **Scripts without spaces** are split in pairs of characters. SQLite's word mode takes a whole Japanese sentence as one word.

### Asking in one language, finding in another

Question in the language of the column, texts in English:

| | German | Spanish | Japanese | Arabic |
|---|--:|--:|--:|--:|
| Ours | 0.301 | 0.294 | 0.125 | 0.074 |
| Vectors alone | 0.369 | 0.383 | 0.371 | 0.297 |
| Ours + vectors, weight 0.35 | 0.367 | 0.389 | 0.333 | 0.290 |

Here the gain is large, and no word search can match it.

## 4. Do vectors fit?

**Yes, as an option, without a vector database.**

- **Model.** We used `blink-multilingual-64M-int8` [2]: MIT license, 64 MB plus a 12 MB vocabulary. It is *static*: a table with one vector per word piece, and the vector of a text is an average. That can be written in plain Rust, without an inference engine or a graphics card.
- **Size.** 256 bytes per note. 50,000 notes take 12.8 MB.
- **Search.** At that size, comparing with every vector is simple and exact. Vector databases trade exactness for speed at millions of items.

Why it is not on by default: in the same language it ranged from −0.027 to +0.028, and it multiplies the download by about 90. Larger models score higher, but need an inference engine, which goes against the goal of being light.

## 5. Cost in tokens

What the AI reads matters as much as processor time. The search answered with **893 bytes** on average for five results: date, identifier, the best excerpt and the size of the whole note. The AI then reads only what it needs.

- Identifiers show their shortest unique beginning, usually 4 characters.
- A note that fits in the excerpt needs no second call.
- Sums and counts are done by the program, not by the AI.
- "Nothing found" takes two words, and avoids reading noise.

Real token counts depend on each AI and will be measured when they connect.

## 6. Limits

- **One computer**, in use by other programs. Differences of a few milliseconds mean nothing.
- SQLite was used through Python, with its standard settings and a question that joins all words with OR. An expert could make it faster.
- The collections are **encyclopedic and technical texts**, translated from English. They are not personal notes.
- 250 questions per language: differences of 0.01 or 0.02 may be chance. We ran no significance test.
- The weight 0.35 was chosen on the same data that evaluates it, so its result is slightly optimistic.
- The vector test ran in Python. The Rust version came later, in [study 008](008-hermeneia.md).

## 7. Repeating it

`cargo run --release -p paios-core --example rank CORPUS QUERIES` ranks any collection with one `id<TAB>text` per line.

## References

1. NanoBEIR, multilingual versions. [lightonai](https://huggingface.co/datasets/lightonai/nanobeir-multilingual) (English, German, Spanish, Arabic) and [LiquidAI](https://huggingface.co/datasets/LiquidAI/NanoBEIR-ja) (Japanese).
2. Minish Lab. [blink-multilingual-64M-int8](https://huggingface.co/minishlab/blink-multilingual-64M-int8).
3. SQLite. [FTS5 extension](https://www.sqlite.org/fts5.html).
