//! Accuracy and speed report: `cargo run --release --example eval`.

use std::error::Error;
use std::hint::black_box;
use std::time::{Duration, Instant};

use itn_indic::Normalizer;

const DATA: &str = include_str!("../eval/ml.tsv");
const OUT_OF_SCOPE: &str = "out_of_scope";
const LOAD_RUNS: usize = 20;
const SENTENCE_RUNS: usize = 20;

#[derive(Debug, PartialEq)]
enum Verdict {
    Correct,
    /// This many numbers were left as words; everything else is right.
    Missed(usize),
    /// A number came out wrong, but the surrounding text survived.
    Wrong,
    /// Text that should stay unchanged was changed.
    FalseRewrite,
}

#[derive(Debug)]
struct Row {
    line: usize,
    category: &'static str,
    /// Unmarked text around the numbers; always one longer than `numbers`.
    texts: Vec<&'static str>,
    /// (spoken, written) pairs.
    numbers: Vec<(&'static str, &'static str)>,
}

impl Row {
    fn parse(line: usize, row: &'static str) -> Result<Self, String> {
        let columns: Vec<&str> = row.split('\t').collect();
        let [category, source, mut rest] = columns[..] else {
            return Err(format!("line {line}: expected 3 columns"));
        };
        if category.is_empty() || source.is_empty() || rest.is_empty() {
            return Err(format!("line {line}: empty column"));
        }
        let (mut texts, mut numbers) = (Vec::new(), Vec::new());
        while let Some((text, marked)) = rest.split_once('{') {
            let (number, after) = marked
                .split_once('}')
                .ok_or_else(|| format!("line {line}: missing }}"))?;
            let pair = number
                .split_once("=>")
                .filter(|(spoken, written)| !spoken.is_empty() && !written.is_empty())
                .ok_or_else(|| format!("line {line}: expected {{spoken=>written}}"))?;
            texts.push(text);
            numbers.push(pair);
            rest = after;
        }
        texts.push(rest);
        if texts.iter().any(|text| text.contains(['{', '}'])) {
            return Err(format!("line {line}: stray brace"));
        }
        Ok(Self {
            line,
            category,
            texts,
            numbers,
        })
    }

    /// Build the sentence, leaving number `i` as words when bit `i` of `spoken` is set.
    fn render(&self, spoken: usize) -> String {
        let mut sentence = self.texts[0].to_owned();
        for (i, (words, digits)) in self.numbers.iter().enumerate() {
            sentence.push_str(if spoken >> i & 1 == 1 { words } else { digits });
            sentence.push_str(self.texts[i + 1]);
        }
        sentence
    }

    fn input(&self) -> String {
        self.render(usize::MAX)
    }

    fn expected(&self) -> String {
        self.render(0)
    }

    fn judge(&self, actual: &str) -> Verdict {
        if actual == self.expected() {
            return Verdict::Correct;
        }
        // The combination with the fewest numbers left as words.
        if let Some(missed) = (1..1_usize << self.numbers.len())
            .filter(|&spoken| self.render(spoken) == actual)
            .map(|spoken| spoken.count_ones() as usize)
            .min()
        {
            return Verdict::Missed(missed);
        }
        if !self.numbers.is_empty() && self.text_survived(actual) {
            Verdict::Wrong
        } else {
            Verdict::FalseRewrite
        }
    }

    fn text_survived(&self, actual: &str) -> bool {
        let last = self.texts.len() - 1;
        let Some(mut rest) = actual
            .strip_prefix(self.texts[0])
            .and_then(|rest| rest.strip_suffix(self.texts[last]))
        else {
            return false;
        };
        for text in &self.texts[1..last] {
            let Some((_, after)) = rest.split_once(text) else {
                return false;
            };
            rest = after;
        }
        true
    }
}

fn parse(data: &'static str) -> Result<Vec<Row>, String> {
    data.lines()
        .enumerate()
        .filter(|(_, row)| !row.is_empty() && !row.starts_with('#'))
        .map(|(i, row)| Row::parse(i + 1, row))
        .collect()
}

/// Nearest-rank percentile of sorted, nonempty timings.
fn percentile(sorted: &[Duration], percent: usize) -> Duration {
    sorted[(sorted.len() * percent).div_ceil(100).max(1) - 1]
}

fn milliseconds(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

fn report_accuracy(normalizer: &Normalizer, rows: &[Row]) -> Result<(), Box<dyn Error>> {
    let mut categories: Vec<(&str, usize, usize)> = Vec::new();
    let (mut missed, mut wrong, mut false_rewrites) = (0, 0, 0);
    for row in rows {
        let actual = normalizer.normalize(&row.input())?;
        let verdict = row.judge(&actual);
        let index = categories
            .iter()
            .position(|(name, ..)| *name == row.category)
            .unwrap_or_else(|| {
                categories.push((row.category, 0, 0));
                categories.len() - 1
            });
        categories[index].2 += 1;
        if verdict == Verdict::Correct {
            categories[index].1 += 1;
            continue;
        }
        println!("FAIL eval/ml.tsv:{} {} {verdict:?}", row.line, row.category);
        println!("  input:    {}", row.input());
        println!("  expected: {}", row.expected());
        println!("  actual:   {actual}\n");
        if row.category != OUT_OF_SCOPE {
            match verdict {
                Verdict::Correct => {}
                Verdict::Missed(count) => missed += count,
                Verdict::Wrong => wrong += 1,
                Verdict::FalseRewrite => false_rewrites += 1,
            }
        }
    }

    let (correct, total) = categories
        .iter()
        .filter(|(name, ..)| *name != OUT_OF_SCOPE)
        .fold((0, 0), |sum, (_, correct, total)| {
            (sum.0 + correct, sum.1 + total)
        });
    println!("Sentences correct: {correct}/{total} (out_of_scope not counted)");
    for (name, correct, total) in &categories {
        println!("  {name:<13} {correct}/{total}");
    }
    println!("Errors: {missed} missed, {wrong} wrong, {false_rewrites} false rewrite");
    Ok(())
}

fn report_speed(normalizer: &Normalizer, rows: &[Row]) -> Result<(), Box<dyn Error>> {
    let mut loads = Vec::new();
    for _ in 0..LOAD_RUNS {
        let start = Instant::now();
        let loaded = black_box(Normalizer::new("ml")?);
        loads.push(start.elapsed());
        drop(loaded);
    }
    loads.sort_unstable();

    // The accuracy pass has already warmed up the normalizer.
    let inputs: Vec<String> = rows.iter().map(Row::input).collect();
    let mut sentences = Vec::new();
    for _ in 0..SENTENCE_RUNS {
        for input in &inputs {
            let start = Instant::now();
            black_box(normalizer.normalize(black_box(input))?);
            sentences.push(start.elapsed());
        }
    }
    sentences.sort_unstable();

    println!(
        "Load: median {:.2} ms",
        milliseconds(percentile(&loads, 50))
    );
    println!(
        "Per sentence: median {:.3} ms, p95 {:.3} ms, max {:.3} ms",
        milliseconds(percentile(&sentences, 50)),
        milliseconds(percentile(&sentences, 95)),
        milliseconds(percentile(&sentences, 100)),
    );
    if cfg!(debug_assertions) {
        println!("Debug build: add --release for meaningful timings.");
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let rows = parse(DATA)?;
    if rows.is_empty() {
        return Err("eval/ml.tsv has no rows".into());
    }
    let normalizer = Normalizer::new("ml")?;
    report_accuracy(&normalizer, &rows)?;
    report_speed(&normalizer, &rows)
}

#[cfg(test)]
mod tests {
    use super::{DATA, Duration, Row, Verdict, parse, percentile};

    #[test]
    fn judges_each_error_type() {
        let row = Row::parse(1, "c\ts\ta {two=>2} b {three=>3} c").unwrap();
        assert_eq!(row.input(), "a two b three c");
        assert_eq!(row.expected(), "a 2 b 3 c");
        for (actual, verdict) in [
            ("a 2 b 3 c", Verdict::Correct),
            ("a two b 3 c", Verdict::Missed(1)),
            ("a two b three c", Verdict::Missed(2)),
            ("a 2 b 4 c", Verdict::Wrong),
            ("a 2 x 3 c", Verdict::FalseRewrite),
            ("a 2 b 3 x", Verdict::FalseRewrite),
        ] {
            assert_eq!(row.judge(actual), verdict, "{actual}");
        }
    }

    #[test]
    fn any_change_to_an_unmarked_row_is_a_false_rewrite() {
        let row = Row::parse(1, "unchanged\ts\tone tea").unwrap();
        assert_eq!(row.judge("one tea"), Verdict::Correct);
        assert_eq!(row.judge("1 tea"), Verdict::FalseRewrite);
    }

    #[test]
    fn rejects_malformed_rows() {
        for row in [
            "c\ttext",
            "c\t\ttext",
            "c\ts\t{two=>2",
            "c\ts\t{two}",
            "c\ts\t{two=>}",
            "c\ts\ttwo=>2}",
        ] {
            assert!(Row::parse(1, row).is_err(), "{row}");
        }
    }

    #[test]
    fn data_file_is_valid() {
        assert!(!parse(DATA).unwrap().is_empty());
    }

    #[test]
    fn percentiles_use_nearest_rank() {
        let timings: Vec<Duration> = (1..=20).map(Duration::from_millis).collect();
        assert_eq!(percentile(&timings, 50), Duration::from_millis(10));
        assert_eq!(percentile(&timings, 95), Duration::from_millis(19));
        assert_eq!(percentile(&timings, 100), Duration::from_millis(20));
    }
}
