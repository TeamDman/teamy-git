use crate::domain::ByteRange;
use crate::domain::DiffLine;
use gix::diff::blob::Algorithm;
use gix::diff::blob::Diff;
use gix::diff::blob::InternedInput;
use std::iter;
use std::ops::Range;

/// A borrowed token and its location in one side of a contiguous change.
/// Identifiers and whitespace stay together. Operators are compared a
/// character at a time so that a single changed sign is easy to spot.
#[derive(Clone, Copy)]
pub(super) struct EditToken<'a> {
    text: &'a str,
    start: usize,
    row: usize,
}

impl<'a> EditToken<'a> {
    fn from_line(row: usize, line: &'a str) -> impl Iterator<Item = Self> {
        let mut chars = line.char_indices().peekable();
        let word = |ch: char| ch == '_' || ch == '$' || ch.is_alphanumeric();
        iter::from_fn(move || {
            let (start, ch) = chars.next()?;
            if word(ch) {
                while chars.next_if(|(_, c)| word(*c)).is_some() {}
            } else if ch.is_whitespace() {
                while chars.next_if(|(_, c)| c.is_whitespace()).is_some() {}
            }
            let end = chars.peek().map_or(line.len(), |(i, _)| *i);
            Some(Self {
                text: &line[start..end],
                start,
                row,
            })
        })
    }

    fn diff(left: &[Self], right: &[Self]) -> Diff {
        let mut input = InternedInput::default();
        input.update_before(left.iter().map(|p| p.text));
        input.update_after(right.iter().map(|p| p.text));
        Diff::compute(Algorithm::Myers, &input)
    }

    fn range(tokens: &[Self], span: Range<u32>) -> Option<ByteRange> {
        if span.is_empty() {
            return None;
        }
        let first = tokens[span.start as usize];
        let last = tokens[span.end as usize - 1];
        Some(ByteRange {
            start: first.start,
            end: last.start + last.text.len(),
        })
    }

    pub(super) fn edits(before: &'a str, after: &'a str) -> (Vec<ByteRange>, Vec<ByteRange>) {
        const LIMIT: usize = 1024;
        let mut removed = Vec::new();
        let mut added = Vec::new();
        if before != after {
            // Do not paint the entire indentation on both sides of
            // a statement which moved in or out by one level.
            let prefix = before
                .chars()
                .zip(after.chars())
                .take_while(|(a, b)| a == b && a.is_whitespace())
                .map(|(c, _)| c.len_utf8())
                .sum::<usize>();
            let before = &before[prefix..];
            let after = &after[prefix..];
            let left: Vec<_> = Self::from_line(0, before).take(LIMIT + 1).collect();
            let right: Vec<_> = Self::from_line(0, after).take(LIMIT + 1).collect();
            if left.len() + right.len() <= LIMIT {
                for edit in Self::diff(&left, &right).hunks() {
                    removed.extend(Self::range(&left, edit.before));
                    added.extend(Self::range(&right, edit.after));
                }
                for range in removed.iter_mut().chain(&mut added) {
                    range.start += prefix;
                    range.end += prefix;
                }
            }
        }
        (removed, added)
    }

    /// Equal tokens are ordered on both sides. Keep a line match only if
    /// it is the strongest choice for each side, so one inserted statement
    /// cannot shift every following line in a replacement.
    pub(super) fn anchors(before: &'a [DiffLine], after: &'a [DiffLine]) -> Vec<(usize, usize)> {
        const LIMIT: usize = 8192;
        let tokens = |lines: &'a [DiffLine]| {
            lines
                .iter()
                .enumerate()
                .flat_map(|(i, l)| Self::from_line(i, &l.text))
                .filter(|p| !p.text.trim().is_empty())
                .take(LIMIT + 1)
                .collect::<Vec<_>>()
        };
        let left = tokens(before);
        let right = tokens(after);
        if left.len() + right.len() > LIMIT {
            return Vec::new();
        }
        let diff = Self::diff(&left, &right);
        let common_left = (0u32..).zip(&left).filter(|(i, _)| !diff.is_removed(*i));
        let common_right = (0u32..).zip(&right).filter(|(i, _)| !diff.is_added(*i));
        let mut scores = Vec::<(usize, usize, usize)>::new();
        for ((_, a), (_, b)) in common_left.zip(common_right) {
            let weight = a.text.len();
            if let Some((i, j, total)) = scores.last_mut()
                && (*i, *j) == (a.row, b.row)
            {
                *total += weight;
            } else {
                scores.push((a.row, b.row, weight));
            }
        }
        let mut best_left = vec![(0, 0); before.len()];
        let mut best_right = vec![(0, 0); after.len()];
        for &(i, j, total) in &scores {
            if total > best_left[i].0 {
                best_left[i] = (total, j);
            }
            if total > best_right[j].0 {
                best_right[j] = (total, i);
            }
        }
        scores
            .into_iter()
            .filter(|&(i, j, total)| {
                (total >= 2 || before[i].text.trim() == after[j].text.trim())
                    && best_left[i].1 == j
                    && best_right[j].1 == i
            })
            .map(|(i, j, _)| (i, j))
            .collect()
    }
}
