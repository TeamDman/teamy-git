use super::FindHit;
use crate::domain::ByteRange;
use crate::domain::FindOptions;
use regex::Regex;
use regex::RegexBuilder;
use regex::escape;
use teamy_git_symbols::identifier_part;

#[derive(Debug, Clone)]
pub struct FindPattern {
    pattern: Regex,
    whole_word: bool,
}

impl FindPattern {
    pub const LIMIT: usize = 1024;

    /// # Errors
    /// Rejects multiline, empty or oversized literals and patterns that exceed the compiler limit.
    pub fn new(options: &FindOptions) -> eyre::Result<Self> {
        let text = &options.text;
        eyre::ensure!(
            !text.is_empty() && text.len() <= Self::LIMIT && !text.contains(['\r', '\n', '\0']),
            "Enter a single line of text between 1 and {} UTF-8 bytes.",
            Self::LIMIT
        );
        let pattern = RegexBuilder::new(&escape(text))
            .case_insensitive(!options.case_sensitive)
            .build()
            .map_err(|_error| eyre::eyre!("Search text is too complex. Use a shorter phrase."))?;
        Ok(Self {
            pattern,
            whole_word: options.whole_word,
        })
    }

    /// One pass over the bytes between hits keeps Unicode column calculation
    /// linear even for repeated single-character matches on a very long line.
    pub fn hits<'a>(&'a self, row: usize, text: &'a str) -> impl Iterator<Item = FindHit> + 'a {
        let mut previous = 0;
        let mut column = 1;
        self.pattern
            .find_iter(text)
            .filter(move |m| {
                !self.whole_word
                    || (!text[..m.start()]
                        .chars()
                        .next_back()
                        .is_some_and(identifier_part)
                        && !text[m.end()..].chars().next().is_some_and(identifier_part))
            })
            .map(move |m| {
                let start = m.start();
                column += text[previous..start].chars().count();
                previous = start;
                FindHit {
                    row,
                    bytes: ByteRange {
                        start,
                        end: m.end(),
                    },
                    column,
                }
            })
    }
}

#[test]
fn literal_matches_return_original_offsets_and_unicode_columns() {
    let mut options = FindOptions {
        text: "fÖo()".into(),
        ..FindOptions::default()
    };
    let text = "🦀\tföo() FoO() FÖO()";
    let insensitive = FindPattern::new(&options).unwrap();
    let hits = insensitive.hits(17, text).collect::<Vec<_>>();
    assert_eq!(hits.len(), 2);
    assert_eq!((hits[0].row, hits[0].column), (17, 3));
    assert_eq!(hits[1].column, 15);
    assert_eq!(&text[hits[1].bytes.start..hits[1].bytes.end], "FÖO()");
    options.case_sensitive = true;
    assert_eq!(FindPattern::new(&options).unwrap().hits(0, text).count(), 0);
    options.text = "[]()+.*?".into();
    assert_eq!(
        FindPattern::new(&options)
            .unwrap()
            .hits(0, "x[]()+.*?")
            .next()
            .unwrap()
            .column,
        2
    );
}

#[test]
fn whole_identifiers_and_input_limits() {
    let mut options = FindOptions {
        text: "run".into(),
        whole_word: true,
        ..FindOptions::default()
    };
    let pattern = FindPattern::new(&options).unwrap();
    let text = "run_now run() RUN Runπ rerun $run run2 run";
    assert_eq!(pattern.hits(0, text).count(), 3);
    for value in [
        String::new(),
        "x\ny".into(),
        "a\rb".into(),
        "\0".into(),
        "π".repeat(513),
    ] {
        options.text = value;
        assert!(
            FindPattern::new(&options)
                .unwrap_err()
                .to_string()
                .contains("single line")
        );
    }
}
