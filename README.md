# Inverse Text Normalization for Indian languages

**[Try the live demo](https://vv99-indic-rs-demo.hf.space/)**: speak or upload Malayalam audio and see the numbers written as digits. No setup needed.

## 1. What The Project Is For

`itn-indic` is a Rust library that implements inverse text normalization (ITN). It targets Indian languages, starting with Malayalam: `അഞ്ച്` becomes `5`.

Python uses Pynini to combine Malayalam word mappings and grammar rules into a weighted finite-state transducer (WFST). Rust executes that compiled graph using `rustfst`.

### 1.1 What Is ITN

Inverse text normalization converts spoken-form text, into standard written forms.

| Input | Output |
|-------|--------|
| എനിക്ക് നൂറ്റി ഇരുപത്തിയഞ്ച് രൂപ വേണം | എനിക്ക് 125 രൂപ വേണം |

## 2. Repositories Used

- [Open-Speech-EkStep/indic-punct](https://github.com/Open-Speech-EkStep/indic-punct): reference for Malayalam number vocabulary and Pynini grammar composition.
- [NVIDIA/NeMo-text-processing](https://github.com/NVIDIA/NeMo-text-processing): reference for the Python Pynini approach used to build the WFST graph.
- [FluidInference/text-processing-rs](https://github.com/FluidInference/text-processing-rs): reference for Rust library structure and WFST integration patterns.

These are reference repositories, not runtime dependencies. This crate has its own shared Rust runtime using `rustfst`.

### 2.1 Why Build This

- `indic-punct` has partial Malayalam ITN support.
- `text-processing-rs` has a Rust runtime but no Malayalam ITN support.
- Build this for missing Malayalam support and a Rust runtime.

## 3. What Is Currently Being Added

| Type | Language |
|-------|--------|
| numbers | malayalam (ml) |
| decimals | malayalam (ml) |
| fractions | malayalam (ml) |

## 4. Use In Your Rust Application

### 4.1 Installation

Add this dependency to your application's `Cargo.toml`:

```toml
[dependencies]
itn-indic = "0.1.1"
```

Requires Rust 1.90 or newer. The compiled graph is bundled with the crate and embedded in your application's executable. No repository checkout, Python, Pynini, native OpenFst, or separate graph files are needed to build or run your application.

### 4.2 Quick Start

```rust
use itn_indic::{AppError, Normalizer};

fn main() -> Result<(), AppError> {
    let normalizer = Normalizer::new("ml")?;

    assert_eq!(normalizer.normalize("അഞ്ച് രൂപ")?, "5 രൂപ");
    assert_eq!(normalizer.normalize("രണ്ട് പോയിന്റ് പൂജ്യം അഞ്ച്")?, "2.05");
    assert_eq!(normalizer.normalize("മൂന്ന് ബാർ നാല്")?, "3/4");
    Ok(())
}
```

Initialize once at application startup and reuse the normalizer for incoming text. Pass complete phrases or sentences, not individual words. `normalize` is synchronous CPU work; in an async backend, use your runtime's blocking-work mechanism when needed to avoid blocking request executors.

### 4.3 Public API

| Method | Returns | Purpose |
|--------|---------|---------|
| `Normalizer::new(language: &str)` | `Result<Normalizer, AppError>` | Load the bundled graph; only exact lowercase `"ml"` is supported |
| `normalizer.normalize(input: &str)` | `Result<String, AppError>` | Normalize supported expressions in a sentence |
| `error.code()` | `&'static str` | Obtain a stable, machine-readable error code |

`AppError` implements `std::error::Error` and `Display`. Propagate errors with `?` as above, or handle them using `code()`; do not depend on diagnostic message wording.

| Error Code | Meaning |
|------------|---------|
| `UNSUPPORTED_LANGUAGE` | The language is not `"ml"` |
| `INVALID_INPUT` | Input contains NUL or reserved fraction markers U+E000-U+E002 |
| `GRAPH_LOAD_FAILED` | The bundled graph could not be loaded |
| `GRAPH_EXECUTION_FAILED` | Graph execution or output decoding failed |

### 4.4 Supported Behavior

- Malayalam ITN for whole numbers `0` through `999999999`, unsigned decimals, and fractions. TN, signs, dates, currency formatting, and other languages are not implemented.
- Empty input returns an empty string. Unrelated text is preserved; unsupported expressions may partially normalize because this is sentence rewriting, not whole-input validation.
- Fractions preserve their spoken components without reduction: `രണ്ട് ബാർ നാല്` becomes `2/4`.
- Graph updates require a new crate build; there are no runtime model downloads or grammar-compilation steps.

## 5. How To Set It Up Locally

This section is for contributors changing the grammar or working on this repository, not applications consuming the crate.

For the Python steps, use Linux or WSL on x86-64 and Python 3.12 with pip and venv available. A current stable Rust toolchain is only needed for the Rust build.

Run from `inverse-text-normalization-indic/`:

### Step 1: Build The WFST With Python

Create and activate the Python environment:

```sh
python3.12 -m venv .venv
source .venv/bin/activate
```

Install the dependencies:

```sh
python -m pip install -r requirements.txt
```

Compile the rules into `wfst/ml/assets/numbers.fst`:

```sh
python tools/compile.py
```

### Step 2: Run The Python Tests

```sh
python -m unittest discover -s wfst/ml/tests
```

The compiler integration test rebuilds the full grammar five times; each subprocess has a 30-second timeout.

### Step 3: Try Your Own Input

Pass your text as a quoted argument:

```sh
python tools/normalize.py "മുപ്പത്തിയേഴ്"
# Output: 37
```

Try a decimal:

```sh
python tools/normalize.py "രണ്ട് പോയിന്റ് പൂജ്യം അഞ്ച്"
# Output: 2.05
```

Try a fraction:

```sh
python tools/normalize.py "മൂന്ന് ബാർ നാല്"
# Output: 3/4
```

This reads `wfst/ml/assets/numbers.fst` without rebuilding or modifying it, and prints the result.

### Step 4: Build The Rust Library

Rust embeds the compiled WFST and executes it without Python:

```sh
cargo build
cargo test
```

### Step 5: Run the sentence and command-line tests:

```sh
cargo test --test sentences
```

`tests/sentences.rs` contains Malayalam sentence regressions, not a collected ASR corpus. They check whole-number, decimal, and fraction phrases, multiple numbers, surrounding text, whitespace, and mixed Malayalam-English input.

### Step 6: Try A Full Sentence In Rust

Pass the entire sentence as one quoted argument, not word by word:

```sh
cargo run -- "എനിക്ക് നൂറ്റി ഇരുപത്തിയഞ്ച് രൂപ വേണം"
# Output: എനിക്ക് 125 രൂപ വേണം
```

Try a sentence containing a decimal:

```sh
cargo run -- "അളവ് മൂന്ന് ദശാംശം ഇരുപത്തഞ്ച് കിലോ."
# Output: അളവ് 3.25 കിലോ.
```

Try a sentence containing a mixed number:

```sh
cargo run -- "ഒന്നര കിലോ അരി വേണം."
# Output: 1 1/2 കിലോ അരി വേണം.
```

Fractions keep their spoken components without reduction: `രണ്ട് ബാർ നാല്` becomes `2/4`. Denominator-first forms such as `നാലിൽ മൂന്ന്` become `3/4`, with denominators limited to 1-100; bar forms use the full existing number range. Fused numerator-one forms also work: `മൂന്നിലൊന്ന്` becomes `1/3`, and `അഞ്ചിലൊന്ന്` becomes `1/5`. Denominator-first forms accept optional `ഭാഗം` after any numerator, and contextual `ഒരു` for 1: `നാലിൽ ഒരു ഭാഗം` becomes `1/4`, and `നാലിൽ മൂന്ന് ഭാഗം` becomes `3/4`. Other numerators still require whitespace.

Internally, denominator-first fractions use markers U+E000-U+E002 and a small post-processing step in both Python and Rust to swap the digit strings. This keeps the graph compact without reducing the supported number ranges. These markers are rejected in user input; malformed graph markers raise an error rather than appearing in the result.

Mixed numbers require explicit joins such as `രണ്ടര` or `രണ്ടേ കാൽ`. Plain adjacency preserves the word: `അഞ്ച് കാൽ മേശ` becomes `5 കാൽ മേശ`, not `5 1/4 മേശ`. Standalone `അര കിലോ` still becomes `1/2 കിലോ`; the ordinary noun `പകുതി` remains prose.

Before lakh or crore, fractional counts use fixed digit endings: `രണ്ടര ലക്ഷം രൂപ` becomes `250000 രൂപ`, and `മൂന്നേ മുക്കാൽ കോടി` becomes `37500000`. Whole counts follow the existing 1-99 limit; bare `അര ലക്ഷം` becomes `50000`. Extra remainders and fractional lakh amounts inside crore expressions are not combined.

The Rust command uses the embedded `numbers.fst`, prints the normalized text.

### Step 7: Run The Evaluation

The tests check that known cases still work. The evaluation gives a score on 98 handwritten and real spoken sentences:

```sh
cargo run --release --example eval
```

Keep `--release`; debug timings are misleading. If you changed the grammar, run `python tools/compile.py` first.

It prints each failure with its line in `eval/ml.tsv`, then accuracy by category, load time, and time per sentence. Failures do not stop the run.

Sample output, shortened; your scores and timings may differ:

![Sample evaluation output: two failures, then 82/88 sentences correct with scores by category and timings](docs/eval-results.png)

| Result | Meaning |
|--------|---------|
| `Missed` | The number was left as words |
| `Wrong` | The number was converted incorrectly or only partly |
| `FalseRewrite` | Text that should stay unchanged was changed |
| `out_of_scope` | Unsupported text such as dates, times, and signs; reported but not counted in the score |

To add a sentence, add a line to `eval/ml.tsv` with three tab-separated columns: category, source, and text. Mark each number as `{spoken=>written}`; a sentence without marks must stay unchanged:

```text
small	handwritten	{ഇരുപത്തി അഞ്ച്=>25} കുട്ടികൾ വന്നു.
unchanged	handwritten	എനിക്ക് ഒരു ചായ വേണം.
```

Write the answer by hand before running the evaluation; do not copy it from the output. The real sentences come from [AI4Bharat IndicVoices](https://huggingface.co/datasets/ai4bharat/IndicVoices) (CC BY 4.0).
