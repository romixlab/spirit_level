//! Words, sentences and syllables of prose: the counting the prose lints and the reading metrics share.

/// The words of a text: runs of letters, digits, `'`, `-` and `_` that hold a letter or digit
pub fn words(text: &str) -> Vec<&str> {
    text.split(|c: char| !(c.is_alphanumeric() || c == '\'' || c == '-' || c == '_'))
        .filter(|w| w.chars().any(char::is_alphanumeric))
        .collect()
}

/// Abbreviations whose dot ends no sentence, case-insensitive. `No` is handled on its own: only capitalised and
/// before a number is it the abbreviation, never the word "no"
const ABBREVIATIONS: &[&str] = &[
    "e.g", "i.e", "etc", "vs", "cf", "approx", "fig", "mr", "mrs", "dr",
];

/// Whether a word is a quantity, such as `65`, `0.01` or `1,000`
fn quantity(word: &str) -> bool {
    word.ends_with(|c: char| c.is_ascii_digit()) && !word.contains(char::is_alphabetic)
}

/// Whether text starts with a capital letter, Markdown emphasis, brackets and quotes aside
fn starts_capitalised(text: &str) -> bool {
    text.trim_start()
        .trim_start_matches(['*', '_', '[', '(', '"', '\'', '“', '‘'])
        .starts_with(char::is_uppercase)
}

/// Whether the dot at the end of `head` belongs to the sentence `rest` goes on with
fn dot_goes_on(head: &str, rest: &str) -> bool {
    let mut back = head.rsplit(|c: char| c.is_whitespace() || c == '(');
    let word = back.next().unwrap_or("");
    let lower = word.to_lowercase();
    let stem = lower.trim_end_matches('.');
    if stem == "no" {
        // "No." is the abbreviation only capitalised and before a number; lowercase "no." is the word
        return word.trim_end_matches('.') == "No"
            && rest.trim_start().starts_with(|c: char| c.is_ascii_digit());
    }
    if ABBREVIATIONS.contains(&stem) {
        return true;
    }
    let letter = word.chars().count() == 1 && word.chars().all(char::is_alphabetic);
    let number = !word.is_empty() && word.chars().all(|c| c.is_ascii_digit());
    if !letter && !number {
        return false;
    }
    // "J. Smith" is an initial; "0.01 K. Its" is a unit after its quantity
    let initial = letter
        && word.starts_with(char::is_uppercase)
        && !back.find(|w| !w.is_empty()).is_some_and(quantity);
    initial || !starts_capitalised(rest)
}

/// The sentences of a paragraph
///
/// A sentence ends after `.`, `!` or `?` followed by a space, unless the dot follows an abbreviation. A dot after a
/// number or a single letter ends it only before a capital letter, and never after an initial (a capital letter
/// that follows no number). A dot after code or a bracket (`` `x`. ``, `` [`x`]. ``, or either masked to spaces)
/// ends a sentence. What holds no word, such as code alone masked to spaces, is no sentence.
pub fn sentences(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let b = text.as_bytes();
    for (i, &c) in b.iter().enumerate() {
        if !matches!(c, b'.' | b'!' | b'?') || b.get(i + 1).is_some_and(|n| *n != b' ') {
            continue;
        }
        if c == b'.' && dot_goes_on(&text[start..i], &text[i + 1..]) {
            continue;
        }
        let s = text[start..=i].trim();
        if !words(s).is_empty() {
            out.push(s);
        }
        start = i + 1;
    }
    let s = text[start..].trim();
    if !words(s).is_empty() {
        out.push(s);
    }
    out
}

/// The syllables of an English word: groups of vowels, less a silent final `e`, `es` or `ed`, at least one. A
/// common heuristic, not a dictionary count
pub fn syllables(word: &str) -> usize {
    let w: Vec<u8> = word
        .bytes()
        .filter(u8::is_ascii_alphabetic)
        .map(|b| b.to_ascii_lowercase())
        .collect();
    if w.is_empty() {
        return 0;
    }
    if w.len() <= 3 {
        return 1;
    }
    let vowel = |b: u8| matches!(b, b'a' | b'e' | b'i' | b'o' | b'u' | b'y');
    let mut end = w.len();
    let n = w.len();
    if w.ends_with(b"ed") || (w.ends_with(b"es") && !matches!(w[n - 3], b'l') && !vowel(w[n - 3])) {
        end -= 2;
    } else if w[n - 1] == b'e' && !matches!(w[n - 2], b'l') && !vowel(w[n - 2]) {
        end -= 1;
    }
    let w = &w[usize::from(w[0] == b'y')..end];
    let mut groups = 0;
    let mut i = 0;
    while i < w.len() {
        if vowel(w[i]) {
            groups += 1;
            // a group is one or two vowels in a row
            i += if w.get(i + 1).is_some_and(|b| vowel(*b)) {
                2
            } else {
                1
            };
        } else {
            i += 1;
        }
    }
    groups.max(1)
}

/// Flesch reading ease: 206.835 - 1.015 × words per sentence - 84.6 × syllables per word; None without words or
/// sentences
pub fn flesch(words: usize, sentences: usize, syllables: usize) -> Option<f64> {
    (words > 0 && sentences > 0).then(|| {
        206.835
            - 1.015 * (words as f64 / sentences as f64)
            - 84.6 * (syllables as f64 / words as f64)
    })
}

/// Forms of "to be" that start a passive
const BE: &[&str] = &[
    "am", "is", "are", "was", "were", "be", "been", "being", "isn't", "aren't", "wasn't", "weren't",
];

/// Words that may stand between "to be" and the participle
const BETWEEN: &[&str] = &[
    "not", "also", "always", "never", "often", "then", "now", "only", "still", "first", "all",
    "both", "each", "rarely", "seldom", "just", "already", "even",
];

/// Past participles that do not end in `-ed`
const IRREGULAR: &[&str] = &[
    "beaten",
    "begun",
    "bitten",
    "blown",
    "bound",
    "broken",
    "brought",
    "bought",
    "built",
    "caught",
    "chosen",
    "cut",
    "done",
    "drawn",
    "driven",
    "eaten",
    "fallen",
    "fed",
    "felt",
    "flown",
    "forbidden",
    "forgotten",
    "found",
    "frozen",
    "given",
    "grown",
    "heard",
    "held",
    "hidden",
    "hit",
    "hung",
    "kept",
    "known",
    "laid",
    "led",
    "left",
    "lit",
    "lost",
    "made",
    "meant",
    "mistaken",
    "overridden",
    "paid",
    "put",
    "read",
    "rewritten",
    "ridden",
    "run",
    "said",
    "seen",
    "sent",
    "set",
    "shaken",
    "shown",
    "shut",
    "sold",
    "spent",
    "split",
    "spoken",
    "stolen",
    "struck",
    "stuck",
    "sworn",
    "taken",
    "taught",
    "thought",
    "thrown",
    "told",
    "understood",
    "undone",
    "won",
    "worn",
    "written",
];

/// Whether a sentence reads as passive.
///
/// A form of "to be", at most two words such as "not" or an `-ly` adverb, then a past participle (`-ed`, or an
/// irregular one such as "written"). A heuristic: "is tired" counts too.
pub fn passive(sentence: &str) -> bool {
    let ws: Vec<String> = words(sentence).iter().map(|w| w.to_lowercase()).collect();
    ws.iter().enumerate().any(|(i, w)| {
        if !BE.contains(&w.as_str()) {
            return false;
        }
        let mut j = i + 1;
        while j < ws.len()
            && j <= i + 2
            && (BETWEEN.contains(&ws[j].as_str()) || (ws[j].len() > 4 && ws[j].ends_with("ly")))
        {
            j += 1;
        }
        ws.get(j).is_some_and(|p| participle(p))
    })
}

fn participle(w: &str) -> bool {
    IRREGULAR.contains(&w)
        || (w.len() >= 4
            && w.ends_with("ed")
            && !w.ends_with("eed")
            && w.chars().all(|c| c.is_ascii_alphabetic()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splitting() {
        assert_eq!(
            sentences("One e.g. two. Three is 3.5 ms! Four?"),
            vec!["One e.g. two.", "Three is 3.5 ms!", "Four?"]
        );
        assert_eq!(sentences("Ask J. Smith. Then go.").len(), 2);
        assert_eq!(sentences("Do steps 1. and 2. in order.").len(), 1);
    }

    #[test]
    fn lowercase_no_ends_a_sentence() {
        assert_eq!(
            sentences("A lab instrument has to say no. A bench supply agrees."),
            vec!["A lab instrument has to say no.", "A bench supply agrees."]
        );
        assert_eq!(
            sentences("See No. 5 below. It is the odd one."),
            vec!["See No. 5 below.", "It is the odd one."]
        );
        assert_eq!(sentences("No. Not that one."), vec!["No.", "Not that one."]);
    }

    #[test]
    fn a_number_or_unit_ends_a_sentence_before_a_capital() {
        for (text, first) in [
            (
                "It compares it with 1 and 1000. What the type adds is a name.",
                "It compares it with 1 and 1000.",
            ),
            (
                "It moves in steps of 0.01 K. Its first parameter is the offset.",
                "It moves in steps of 0.01 K.",
            ),
            (
                "A u16 counts to 65 535. A float goes further.",
                "A u16 counts to 65 535.",
            ),
            ("Wait for 5 s. **Then** read.", "Wait for 5 s."),
        ] {
            let got = sentences(text);
            assert_eq!((got.len(), got[0]), (2, first), "{text}");
        }
        for text in [
            "Ask J. K. Rowling and J. Smith about it",
            "See Fig. A for the layout",
            "Some units, e.g. A and V, i.e. SI ones",
            "It counts to 5. then it stops",
        ] {
            assert_eq!(sentences(text), vec![text]);
        }
    }

    #[test]
    fn a_dot_after_code_ends_a_sentence() {
        let masked = "A call gets [                 ]. The lock stays.";
        assert_eq!(sentences(masked).len(), 2);
        assert_eq!(sentences("It returns       . Then it stops.").len(), 2);
        assert_eq!(
            sentences("It runs.       . Then       ,   . It stops."),
            vec!["It runs.", "Then       ,   .", "It stops."]
        );
        assert_eq!(
            sentences("A call gets [`FsError::Locked`]. The lock stays."),
            vec!["A call gets [`FsError::Locked`].", "The lock stays."]
        );
        assert_eq!(
            words("it's a re-run, 3 ms"),
            vec!["it's", "a", "re-run", "3", "ms"]
        );
    }

    #[test]
    fn syllable_counts() {
        assert_eq!(syllables("cat"), 1);
        assert_eq!(syllables("reading"), 2);
        assert_eq!(syllables("make"), 1);
        assert_eq!(syllables("table"), 2);
        assert_eq!(syllables("configuration"), 5);
        assert_eq!(syllables("jumped"), 1);
        assert_eq!(syllables("42"), 0);
    }

    #[test]
    fn passive_sentences() {
        for s in [
            "The page is read from front to back.",
            "Findings are not reported twice.",
            "It was usually checked by hand.",
            "Pages aren't written for machines.",
        ] {
            assert!(passive(s), "{s}");
        }
        for s in [
            "The reader reads the page.",
            "It is indeed fast.",
            "This is red.",
            "A tier is a set of lints.",
            "It is ready.",
        ] {
            assert!(!passive(s), "{s}");
        }
    }

    #[test]
    fn reading_ease() {
        assert_eq!(flesch(0, 0, 0), None);
        let f = flesch(10, 1, 10).unwrap_or_default();
        assert!((f - (206.835 - 10.15 - 84.6)).abs() < 1e-9, "{f}");
    }
}
