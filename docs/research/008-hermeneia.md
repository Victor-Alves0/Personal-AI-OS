# 008 · Hermeneia: search by meaning, in any language

**January 2, 2027** · Experiment

*Hermeneia is Greek for interpretation, and for carrying a meaning from one language to another.*

## Summary

**Question.** [Study 006](006-thesaurus.md) left vectors as an option for search across languages. Do they help in our own code, in any language, without making worse what already works?

**Method.** We wrote the model in plain Rust and compared the word search with words and meaning together, on a collection translated into 122 languages and scripts, and on others written by people. The formula was chosen on half of the languages, and the results below are from the other half.

**Results.** Asking in the language of the notes, quality went from 0.737 to 0.784 on average, and fell in 9 of 61 languages, by 0.028 at most. Asking in English for notes in another language, it went from 0.234 to 0.612. A word, name or number that only one note has comes first as often as before, or more. Languages with little text on the internet gain little. With 50,000 notes, opening takes 3 s more and a search 22 ms instead of 8.

**Conclusion.** Worth having as an option, off by default, because it takes a download of 76 MB and helps little who writes in a language that the model does not know well.

## 1. The model

`blink-multilingual-64M-int8` [1], MIT license, the same of study 006: 250,000 pieces of words with 256 numbers each. Its author measured it against the other static models of its size and came out ahead, so we did not look for another. A neural network would do better, and would need a library or many times the size and time.

**Our code against the reference.** 96,981 texts, in 122 languages and in 20,000 random strings of Unicode: the pieces were the same in all but two, which had the text `[UNK]` inside. The vectors differ by 0.0005 on average and 0.0037 at most, for being kept in one byte per number.

**A word that says little has a short vector.** "the" measures 24 and "passport" 304; "где" 120 and "паспорт" 333. The search uses this as the weight of each word of the question, so no list of common words is needed, in any language.

## 2. Words and meaning together

`words × part of the question found + 0.5 × closeness`

Words go from 0 to 1, where 1 is the best note by words. When some note is surely close in meaning, the part found counts squared. A note with all the words of the question counts as close as possible. Without these rules, in a vault with many languages, "is my" brought the notes in the language of the question before the answer in another.

A note with no word of the question appears if its closeness passes that of the average note by 0.25, and is a strong match from 0.40. An absolute limit was worse: in languages that the model does not know, all texts look alike.

## 3. In 122 languages

Belebele [2]: 488 texts and 900 questions, translated by people. nDCG@10, words → words and meaning. The formula was not chosen on these 61:

| | Same language | Question in English, notes in the other | Question in the other, notes in English |
|---|--:|--:|--:|
| Average of 61 | 0.737 → 0.784 | 0.234 → 0.612 | 0.289 → 0.569 |
| Worse in | 9 | 0 | 7 |
| Largest fall | 0.028 | | 0.056 |
| The other 61, on which it was chosen | 0.745 → 0.794 | 0.246 → 0.613 | 0.287 → 0.561 |

Some of the 61:

| | Same language | English → it | It → English |
|---|--:|--:|--:|
| Arabic | 0.803 → 0.881 | 0.043 → 0.678 | 0.040 → 0.641 |
| Bengali | 0.756 → 0.859 | 0.050 → 0.694 | 0.033 → 0.644 |
| Chinese, traditional | 0.869 → 0.921 | 0.082 → 0.747 | 0.053 → 0.731 |
| Finnish | 0.732 → 0.873 | 0.226 → 0.711 | 0.385 → 0.677 |
| Greek | 0.838 → 0.907 | 0.133 → 0.670 | 0.110 → 0.652 |
| Hebrew | 0.792 → 0.832 | 0.073 → 0.568 | 0.071 → 0.475 |
| Italian | 0.892 → 0.939 | 0.371 → 0.792 | 0.430 → 0.812 |
| Japanese | 0.829 → 0.928 | 0.061 → 0.759 | 0.064 → 0.783 |
| Korean | 0.883 → 0.924 | 0.170 → 0.695 | 0.113 → 0.673 |
| Swahili | 0.866 → 0.894 | 0.330 → 0.654 | 0.387 → 0.600 |
| Telugu | 0.702 → 0.786 | 0.099 → 0.595 | 0.050 → 0.532 |
| Ukrainian | 0.819 → 0.887 | 0.045 → 0.666 | 0.047 → 0.589 |
| Vietnamese | 0.860 → 0.897 | 0.338 → 0.705 | 0.326 → 0.664 |
| Yoruba | 0.576 → 0.614 | 0.379 → 0.491 | 0.366 → 0.478 |
| Tigrinya | 0.579 → 0.588 | 0.039 → 0.300 | 0.038 → 0.177 |
| Tibetan | 0.486 → 0.480 | 0.036 → 0.075 | 0.270 → 0.230 |

**Where it got worse**, of all 122:

- Same language: Tsonga (−0.028), Ilocano (−0.024), Ganda (−0.018), Urdu in Latin letters (−0.015), Haitian (−0.012), Nyanja (−0.012), and by 0.006 or less Tibetan, Shona, Waray, Guarani, Luo, Sundanese and Igbo.
- Question in the language, notes in English: in Latin letters, Sinhala (−0.060), Nepali (−0.056), Urdu (−0.039), Bengali (−0.020) and Hindi (−0.010); also Shan (−0.048), Tibetan (−0.040), Shona (−0.033), Lingala (−0.014), Oromo (−0.010) and Ganda (−0.006).

These are languages with little text on the internet, or written in letters that are not the usual ones. The words of the question go on counting, so the loss is small, but it is not zero.

## 4. Other collections

Same language, nDCG@10. NanoBEIR [4] is the average of eight collections not used to choose the formula, translated by machine except in English. MIRACL has questions written by people in each language, but **the model was trained on part of it**.

| | NanoBEIR | MIRACL |
|---|--:|--:|
| Arabic |  | 0.605 → 0.653 |
| Bengali | 0.460 → 0.497 | 0.614 → 0.663 |
| Chinese |  | 0.465 → 0.559 |
| English | 0.545 → 0.587 | 0.664 → 0.694 |
| Finnish |  | 0.754 → 0.819 |
| French |  | 0.495 → 0.543 |
| German |  | 0.523 → 0.615 |
| Hindi | 0.461 → 0.504 | 0.566 → 0.625 |
| Indonesian |  | 0.673 → 0.753 |
| Japanese | 0.433 → 0.478 | 0.654 → 0.714 |
| Korean | 0.450 → 0.483 | 0.563 → 0.632 |
| Maithili | 0.433 → 0.462 |  |
| Nepali | 0.424 → 0.459 |  |
| Persian |  | 0.527 → 0.606 |
| Portuguese | 0.493 → 0.517 |  |
| Russian |  | 0.663 → 0.728 |
| Sanskrit | 0.338 → 0.363 |  |
| Serbian | 0.450 → 0.472 |  |
| Spanish |  | 0.696 → 0.733 |
| Swahili |  | 0.625 → 0.724 |
| Tamil | 0.442 → 0.469 |  |
| Telugu |  | 0.684 → 0.895 |
| Thai | 0.394 → 0.396 | 0.638 → 0.667 |
| Vietnamese | 0.450 → 0.469 |  |
| Yoruba |  | 0.751 → 0.788 |

In single collections the largest falls were 0.026 (FEVER in Portuguese), 0.015 (SCIDOCS in Vietnamese) and 0.014 (FEVER in Vietnamese). In Thai, NanoBEIR gains almost nothing: without spaces between words, many texts seem to have all of a question, and the rule that protects exact words then counts for them too. Without that rule Thai would reach 0.431, and the next table would be worse than today.

## 5. A vault with many languages

The same texts, each in one of ten languages by chance: French, Ukrainian, Hebrew, Nepali, Bengali, Chinese, Japanese, Korean, Swahili and Vietnamese.

| The answer is | Words | Words and meaning |
|---|--:|--:|
| In the language of the question | 0.867 | 0.943 |
| In another | 0.026 | 0.190 |

**This is the weakest result.** Texts in the language of the question look closer than they are, and come before. An answer in another language is often found, but not first.

## 6. Names, numbers and exact words

One word, number or name that only one text of MIRACL has, 150 of each in 15 languages. How often that text came first:

| | Words | Words and meaning |
|---|--:|--:|
| A word | 86% | 90% |
| A number | 92% | 92% |
| A name | 96% | 98% |

It did not get worse in any of the 15. Without the rule for a note with all the words, it did: a rare word fell by 2 points on average, up to 4. The low cases are of scripts compared by groups of letters: a word in Thai is first in 48% → 55%, in Telugu 51% → 51%, and a number in Korean 55% → 55%.

## 7. When there is no answer

Half of the texts of Belebele were taken out, so that half of the questions had no answer. What the search says, in % of the questions:

| Question → notes | Answer there: nothing, weak, strong | No answer: nothing, weak, strong |
|---|--:|--:|
| English, by words | 0, 51, 49 | 2, 96, 2 |
| English, with meaning | 0, 19, 81 | 6, 84, 10 |
| Japanese, by words | 15, 70, 15 | 51, 49, 0 |
| Japanese, with meaning | 3, 45, 52 | 35, 62, 3 |
| Hebrew, by words | 8, 69, 23 | 28, 71, 1 |
| Hebrew, with meaning | 7, 62, 31 | 31, 67, 2 |
| English → Spanish, by words | 77, 23, 1 | 93, 7, 0 |
| English → Spanish, with meaning | 14, 52, 34 | 59, 38, 3 |
| Korean → English, by words | 98, 2, 0 | 100, 0, 0 |
| Korean → English, with meaning | 38, 45, 17 | 68, 30, 3 |
| Russian → Korean, by words | 98, 2, 0 | 100, 0, 0 |
| Russian → Korean, with meaning | 54, 38, 7 | 77, 23, 1 |

Strong matches are more often right than before, and a question without an answer still gets lines that do not answer it, almost always under "weak matches". The exception is Thai, in NanoBEIR, which already called strong 76% to 90% of the searches in the wrong collection, and still does in 74% to 88%.

## 8. Long notes

The average of a long text is of no subject. Each note is compared in parts of up to 128 pieces, about 80 words, and the closest counts. Texts of Belebele joined twelve by twelve, nDCG@10, meaning alone:

| | Whole | Parts of 128 | Parts of 64 |
|---|--:|--:|--:|
| English | 0.543 | 0.798 | 0.852 |
| English question, German notes | 0.455 | 0.736 | not measured |

Parts of 64 take twice the memory. With the words, the difference between 128 and 64 is 0.005.

## 9. Time and memory

The real program, encrypted, with 50,000 texts in English, Portuguese and Arabic, 34 MB, on the computer of study 006. 100 searches from the terminal:

| | Off | On |
|---|--:|--:|
| Opening the vault | 3.1 s | 5.4 to 6.1 s |
| Opening it with 20 notes | 0.94 s | 1.08 s |
| Search, median | 8 ms | 22 ms |
| Search, 95th percentile | 11 ms | 32 ms |
| Saving a note, median | 6.6 ms | 6.6 ms |
| Memory while open | 176 MB | 216 MB |
| Most memory, while opening | 260 MB | 354 MB |
| Turning it on, with the download | | 8.7 s |

The time of a search includes starting `paios` in the terminal. The table of the model stays on the disk, and only the pieces that appear are read.

## 10. Limits

- No collection is of personal notes. Belebele has short texts of encyclopedias, news and travel.
- The model was trained on part of MIRACL [3], so its gain there is optimistic.
- The results of the 61 languages were seen after earlier versions of the formula too. Every choice was made on the others, but the separation is not as strict as if they had been seen once.
- The rule for a note with all the words was checked on words of MIRACL in six of the languages of section 6, so that table is slightly optimistic.
- Closeness is not truth: with the wrong subject, a note can still come as a weak match. A short question with a word that the model knows badly, such as "peanut allergy" for a note in Portuguese, found nothing.
- It was measured only on Linux.

## 11. Repeating it

`PAIOS_MODEL=FOLDER cargo run --release -p paios-core --example rank CORPUS QUERIES` ranks any collection with words and meaning, where `FOLDER` has the two files of the model. Without `PAIOS_MODEL` it is the search by words.

## References

1. Minish. [blink-multilingual-64M-int8](https://huggingface.co/minishlab/blink-multilingual-64M-int8), revision `6221f95`. MIT license.
2. Bandarkar, L. et al. [Belebele](https://huggingface.co/datasets/facebook/belebele). CC-BY-SA 4.0.
3. Zhang, X. et al. MIRACL. Part of 18 languages in [NanoMIRACL](https://huggingface.co/datasets/hakari-bench/NanoMIRACL).
4. NanoBEIR, in [English and Portuguese](https://huggingface.co/datasets/lightonai/nanobeir-multilingual), and in other languages by [hakari-bench](https://huggingface.co/hakari-bench) and [Bharat-NanoBEIR](https://huggingface.co/carlfeynman).
