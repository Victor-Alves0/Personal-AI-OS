# 007 · Lethe: should old memories weigh less?

**January 1, 2027** · Experiment

*Lethe is the river of forgetting in Greek myth.*

## Summary

**Question.** As the notes grow over years, how should old and repeated ones stop getting in the way, without hiding or losing what the person wanted?

**Method.** We measured a small loss by age on the collections of [study 006](006-thesaurus.md) and on dated conversations, and a comparison of texts by groups of three letters on pairs judged by people.

**Results.** With a loss of at most 10%, the newer of two versions of the same text wins in 82% of cases one year apart, against 50% before. Search quality does not change when age says nothing. A fact ten years old is still found, unless nearly everything else was written today.

**Conclusion.** Age by date, with a small limit. Propose repeated notes and let the person join them. **Do not count readings.**

## 1. What others do

| Source | Idea | What we take |
|---|---|---|
| ai-memory [1] | Loses weight over time, and slower if read. Joins cold notes. Never erases the original | Ageing without a model; originals are kept |
| Study 005, section 7 | A small recency bonus is stable, and a large one hides facts. Use feeds on itself | A limit, and age only as a tiebreaker |

## 2. The loss by age

`score × (1 − 0.10 × days / (days + 30))`

| Age | 1 day | 1 month | 1 year | 10 years |
|---|--:|--:|--:|--:|
| Loss | 0.3% | 5% | 9.2% | 9.9% |

So **a result that is 12% better always wins**, however old. We compared about 20 forms. Those that lose 20% or more find fewer old facts, and one that loses half, as exponential forgetting does, falls from 0.60 to 0.12 in the worst case below.

### Quality when age says nothing

nDCG@10, as in study 006, with a random age of up to ten years for each text, average of three draws:

| | English | German | Spanish | Japanese | Arabic |
|---|--:|--:|--:|--:|--:|
| Before | 0.598 | 0.460 | 0.507 | 0.469 | 0.427 |
| After | 0.599 | 0.462 | 0.505 | 0.471 | 0.428 |

### The newer among similar ones

Each answer became two versions, each without a random 10% of its words, and one was older. How often the newer came first, in 3,772 comparisons:

| | English | German | Spanish | Japanese | Arabic |
|---|--:|--:|--:|--:|--:|
| Before, by construction | 50% | 50% | 50% | 50% | 50% |
| After: 1 week and 1 year | 82% | 83% | 83% | 71% | 82% |
| After: 1 day and 1 month | 77% | 79% | 80% | 66% | 79% |
| After: 6 months and 5 years | 64% | 66% | 66% | 55% | 66% |

**Real dates.** LongMemEval [2] has 470 questions about dated conversations, in English. We searched in the 10,194 messages of all of them together.

| | Before | After |
|---|--:|--:|
| nDCG@10, all questions | 0.500 | 0.515 |
| An answer among the first 5 | 64.3% | 65.5% |
| Information that changed: the newest before the oldest | 31 of 70 | 35 of 70 |

Four questions in 70 may be chance. Part of the gain in nDCG may come from mixing the conversations of many people, where the date hints at whose they are.

### Old facts

Questions whose answer, ten years old, was among the first five:

| | English | German | Spanish | Japanese | Arabic |
|---|--:|--:|--:|--:|--:|
| Before | 74.4% | 57.6% | 62.4% | 58.8% | 58.8% |
| The others up to 10 years old | 73.6% | 57.2% | 62.4% | 58.4% | 58.0% |
| The others all written today | 64.0% | 51.2% | 56.4% | 50.8% | 49.2% |

The last line is the worst case possible, with thousands of texts of the same subject. The notes of the folder `profile` do not age.

## 3. Counting what is read

Left out.

- **It would measure the wrong thing.** A search already shows whole the notes of up to 160 bytes, so the short ones, such as an allergy, are used without ever being read.
- **It feeds on itself**: what appears is read, and so appears more.
- **It costs.** To last, it must be written. Inside the vault it grows a log that is never rewritten, and travels to every device. Outside, it tells what was read.

Correcting a note makes it recent again, and that is a use that costs nothing.

## 4. Repeated notes

Two notes are similar when they share 60% of the groups of three letters of their words, and the same numbers: another date or amount is another fact. Pairs of sentences judged by people from 0 to 5 [3]:

| | en | de | es | fr | pt | pl | ru | zh |
|---|--:|--:|--:|--:|--:|--:|--:|--:|
| Proposed, and the same (4 or 5) | 62% | 67% | 59% | 67% | 66% | 72% | 70% | 72% |
| Proposed, and at least roughly the same (3 to 5) | 88% | 93% | 86% | 88% | 88% | 94% | 90% | 88% |
| The same, and proposed | 49% | 42% | 45% | 44% | 42% | 36% | 36% | 24% |

These pairs were chosen to be hard. Among 50,000 unrelated texts it proposed 929, in 390 groups, nearly all repeated or written from the same mould. **One proposal in three is not the same fact**, and that is why nothing is joined by itself. What says the same in other words is not found.

## 5. A nearly empty vault

With one note, "Ana is allergic to peanuts", the question "what can Ana not eat" found nothing. Results that answer too little of the question are left out, and with few notes no word is rare enough to count. That limit now starts near zero and is complete at 20 notes. Average of the five languages:

| Notes | Answer shown, before | After | No answer, something shown, before | After |
|--:|--:|--:|--:|--:|
| 1 | 76% | 98% | 15% | 82% |
| 3 | 87% | 98% | 40% | 92% |
| 10 | 87% | 96% | 65% | 96% |
| 20 or more | | the same | | the same |

The price is more lines without the answer: 4.2 instead of 1.3, with 10 notes. They come under "weak matches", as before. With 50 notes it was already 2.9 lines.

## 6. Time and memory

The real program, encrypted, 500 questions through an AI's bridge, on the computer of study 006:

| | 10,000, before | After | 50,000, before | After |
|---|--:|--:|--:|--:|
| Search, median | 1.4 ms | 1.4 ms | 3.9 ms | 2.9 ms |
| Search, 95th percentile | 2.3 ms | 2.2 ms | 8.1 ms | 6.1 ms |
| Memory | 76 MB | 76 MB | 231 MB | 231 MB |
| Find similar notes | | 0.4 to 1.1 s | | 2.2 to 5 s |
| Memory after that | | not measured | | 261 MB |

Differences between before and after in time are noise: other programs were running.

## 7. Limits

- The collections are not personal notes, and only LongMemEval has real dates.
- The limits of 10%, 30 days, 60% and 20 notes were chosen on the same data that evaluates them, so the results are slightly optimistic.
- The sentences of [3] in languages other than English were translated by a machine.

## 8. Repeating it

`cargo run --release -p paios-core --example rank CORPUS QUERIES DATES` ranks any collection with the loss by age. Without `DATES` it is the search as it was.

## References

1. Akita, F. [ai-memory](https://github.com/akitaonrails/ai-memory). MIT license.
2. Wu, D. et al. LongMemEval. [Cleaned version](https://huggingface.co/datasets/xiaowu0162/longmemeval-cleaned), file `longmemeval_oracle`.
3. May, P. [STSb Multi MT](https://github.com/PhilipMay/stsb-multi-mt), test part.
