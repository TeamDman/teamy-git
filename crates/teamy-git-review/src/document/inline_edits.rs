use super::SourceDiff;
use super::edit_token::EditToken;
use crate::domain::DiffLine;
use crate::domain::LineEdits;

impl SourceDiff {
    /// Annotate replacements without changing the unified rows used for
    /// navigation, search, highlighting, and head-only comment anchors.
    pub fn mark_inline_edits(&mut self) {
        // Bound the extra work for generated files and wholesale rewrites.
        // Whole-line changes remain available when the budget is exhausted.
        let mut remaining = 2 * 1024 * 1024;
        for change in self
            .lines
            .chunk_by_mut(|a, b| a.is_change() == b.is_change())
        {
            if change.len() < 2 || !change[0].is_change() || change.len() > 4096 {
                continue;
            }
            let split = change.partition_point(|line| line.head_line.is_none());
            if split == 0 || split == change.len() {
                continue;
            }
            let cost = change
                .iter()
                .map(|line| line.text.len() + 32)
                .sum::<usize>();
            if cost > 96 * 1024 || cost > remaining {
                continue;
            }
            remaining -= cost;
            let (before, after) = change.split_at_mut(split);
            Self::align(before, after);
        }
    }

    fn align(before: &mut [DiffLine], after: &mut [DiffLine]) {
        let anchors = if before.len() == 1 && after.len() == 1 {
            Vec::new()
        } else {
            EditToken::anchors(before, after)
        };
        let (mut old, mut new) = (0, 0);
        for (i, j) in anchors {
            Self::pair_lines(&mut before[old..i], &mut after[new..j]);
            Self::pair(&mut before[i], &mut after[j]);
            old = i + 1;
            new = j + 1;
        }
        Self::pair_lines(&mut before[old..], &mut after[new..]);
    }

    fn pair_lines(before: &mut [DiffLine], after: &mut [DiffLine]) {
        for (a, b) in before.iter_mut().zip(after) {
            Self::pair(a, b);
        }
    }

    fn pair(before: &mut DiffLine, after: &mut DiffLine) {
        let (Some(old), Some(new)) = (before.base_line, after.head_line) else {
            return;
        };
        let (removed, added) = EditToken::edits(&before.text, &after.text);
        let ending_changed = before.ending != after.ending;
        before.inline = Some(Box::new(LineEdits {
            counterpart_line: new,
            ranges: removed,
            ending_changed,
        }));
        after.inline = Some(Box::new(LineEdits {
            counterpart_line: old,
            ranges: added,
            ending_changed,
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::ByteRange;

    fn replaced(before: &str, after: &str) -> SourceDiff {
        let mut diff = SourceDiff::head_only(before);
        for row in &mut diff.lines {
            row.base_line = row.head_line.take();
            row.head_bytes = None;
        }
        diff.lines.extend(SourceDiff::head_only(after).lines);
        diff.base_text_unavailable = false;
        diff.mark_inline_edits();
        diff
    }

    fn changed(row: &DiffLine) -> Vec<&str> {
        row.inline
            .as_ref()
            .unwrap()
            .ranges
            .iter()
            .map(|r| r.slice_utf8(&row.text).unwrap())
            .collect()
    }

    #[test]
    fn identifiers_operators_and_terminators_are_independent() {
        let diff = replaced("if (élève != 21 && ok) 🦀\r\n", "if (猫 == 42 && ok) 🦀\n");
        assert_eq!(changed(&diff.lines[0]), ["élève", "!", "21"]);
        assert_eq!(changed(&diff.lines[1]), ["猫", "=", "42"]);
        for line in &diff.lines {
            let inline = line.inline.as_ref().unwrap();
            assert_eq!(inline.counterpart_line, 1);
            assert!(inline.ending_changed);
        }
        let endings = replaced("α\nbeta\r\n", "α\r\nbeta");
        for line in &endings.lines {
            assert!(line.inline.as_ref().unwrap().ending_changed);
            assert_eq!(changed(line), Vec::<&str>::new());
        }
    }

    #[test]
    fn shared_indentation_is_not_an_edit() {
        let diff = replaced("\u{2003}    call(old)", "\u{2003}        call(new)");
        assert_eq!(changed(&diff.lines[0]), ["old"]);
        assert_eq!(changed(&diff.lines[1]), ["    ", "new"]);
        assert_eq!(
            diff.lines[1].inline.as_ref().unwrap().ranges[0],
            ByteRange { start: 7, end: 11 }
        );
    }

    #[test]
    fn insertion_does_not_shift_subsequent_replacements() {
        let old = "first(old);\nsecond(old);\nthird(old);";
        let new = "first(new);\nextra();\nsecond(new);\nthird(new);";
        for (before, after, expected) in [
            (
                old,
                new,
                vec![Some(1), Some(3), Some(4), Some(1), None, Some(2), Some(3)],
            ),
            (
                new,
                old,
                vec![Some(1), None, Some(2), Some(3), Some(1), Some(3), Some(4)],
            ),
        ] {
            let diff = replaced(before, after);
            let pairs = diff
                .lines
                .iter()
                .map(|line| line.inline.as_ref().map(|pair| pair.counterpart_line))
                .collect::<Vec<_>>();
            assert_eq!(pairs, expected);
            for line in &diff.lines {
                if line.inline.is_some() {
                    assert_eq!(
                        changed(line),
                        [if line.text.contains("old") {
                            "old"
                        } else {
                            "new"
                        }]
                    );
                }
            }
        }
    }

    #[test]
    fn changed_regions_preserve_utf8_order_and_source_anchors() {
        let lines = [
            "",
            "\n",
            " \n",
            "\t",
            "x+y",
            "𝄞 §",
            "#[][]]",
            " xβ  y",
            "日本語、a.β",
            "\r\n",
        ];
        for a in lines {
            for b in lines {
                let mut diff = replaced(a, b);
                let original = diff.clone();
                diff.mark_inline_edits();
                assert_eq!(diff, original);
                for line in &diff.lines {
                    let Some(mark) = &line.inline else { continue };
                    let mut end = 0;
                    for range in &mark.ranges {
                        assert!(end <= range.start);
                        range.slice_utf8(&line.text).unwrap();
                        end = range.end;
                    }
                    if line.head_line.is_some() && !line.text.is_empty() {
                        assert_eq!(
                            line.head_bytes,
                            Some(ByteRange {
                                start: 0,
                                end: line.text.len()
                            })
                        );
                    } else {
                        assert!(line.head_bytes.is_none());
                    }
                }
            }
        }
    }

    #[test]
    fn one_sided_and_oversized_replacements_keep_whole_lines() {
        let long = "+-".repeat(60_000);
        for (a, b) in [("old", ""), ("", "new"), (long.as_str(), "a")] {
            let diff = replaced(a, b);
            assert!(diff.lines.iter().all(|row| row.inline.is_none()));
        }
    }
}
