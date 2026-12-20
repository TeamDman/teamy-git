//! SFM Java templates can contain several alternative class headers above
//! one body. Present one arm per choice to the Java parser. No Liquid code
//! runs and no target is selected. Every byte outside an active arm becomes
//! whitespace while line endings and the offsets of active tokens stay put.
use super::Declaration;
use super::SourceLanguage;
use eyre::Result;
use std::collections::BTreeMap;
use std::ops::Range;

const MAX_PASSES: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Block {
    Root,
    If,
    Case,
    BeforeWhen,
}

#[derive(Debug)]
struct Arm {
    block: Block,
    parent: usize,
    first: usize,
    end: usize,
    required: usize,
    otherwise: bool,
    directive: String,
}

impl Arm {
    fn new(block: Block, parent: usize, first: usize) -> Self {
        Self {
            block,
            parent,
            first,
            end: MAX_PASSES,
            required: first + 1,
            otherwise: false,
            directive: String::new(),
        }
    }
}

/// A bounded syntax aid for explicit line-oriented Java templates.
#[derive(Debug)]
pub struct JavaTemplate<'a> {
    source: &'a str,
    arms: Vec<Arm>,
    parts: Vec<(Range<usize>, usize)>,
}

impl<'a> JavaTemplate<'a> {
    /// Files in these directories can be templates without a file-level directive.
    #[must_use]
    pub fn in_template_directory(path: &str) -> bool {
        path.split('/').any(|dir| dir.ends_with("liquid-template"))
    }

    /// Limit recognition to a template directory or a file selection header.
    /// Ordinary Java strings, comments and text blocks can contain Liquid
    /// examples. Unknown directives or unbalanced blocks use the original text.
    #[must_use]
    pub fn scan(path: &str, source: &'a str) -> Option<Self> {
        if source.len() > 2 * 1024 * 1024
            || !source.contains("{%")
            || !(Self::in_template_directory(path)
                || source
                    .trim_start_matches('\u{feff}')
                    .trim_start()
                    .starts_with("{% project_file_"))
        {
            return None;
        }
        let mut plan = Self {
            source,
            arms: vec![Arm::new(Block::Root, 0, 0)],
            parts: Vec::new(),
        };
        let mut current = 0;
        let mut start = 0;
        let mut offset = 0;
        for line in source.split_inclusive('\n') {
            let end = offset + line.len();
            let trimmed = line.trim_start_matches('\u{feff}').trim();
            if let Some(tag) = trimmed.strip_prefix("{%") {
                let tag = tag.strip_suffix("%}")?;
                if tag.contains("%}") || plan.arms.len() > 32_768 {
                    return None;
                }
                if start < offset {
                    plan.parts.push((start..offset, current));
                }
                let name = tag.split_whitespace().next()?;
                current = plan.directive(current, name)?;
                if matches!(name, "if" | "elsif" | "else" | "when") {
                    let tag = tag.trim();
                    plan.arms[current].directive = if tag.chars().count() > 75 {
                        format!("{}…", tag.chars().take(74).collect::<String>())
                    } else {
                        tag.to_owned()
                    };
                }
                start = end;
            }
            offset = end;
        }
        if start == 0 || current != 0 || plan.arms[0].required > MAX_PASSES {
            return None;
        }
        if start < source.len() {
            plan.parts.push((start..source.len(), 0));
        }
        Some(plan)
    }

    // Each sibling group can use the same passes. Within a group, allocate
    // consecutive passes to alternatives, allowing space for nested choices.
    // The final arm remains visible when another group needs more passes.
    fn directive(&mut self, current: usize, tag: &str) -> Option<usize> {
        let arm = &mut self.arms[current];
        let parent = arm.parent;
        let next = match (tag, arm.block) {
            ("if", _) => Arm::new(Block::If, current, arm.first),
            ("case", _) => Arm::new(Block::BeforeWhen, current, arm.first),
            ("when", Block::BeforeWhen) => {
                arm.block = Block::Case;
                return Some(current);
            }
            ("when", Block::Case) | ("elsif", Block::If) | ("else", Block::If | Block::Case)
                if !arm.otherwise =>
            {
                arm.end = arm.required;
                let mut next = Arm::new(arm.block, parent, arm.end);
                next.otherwise = tag == "else";
                next
            }
            ("endif", Block::If) | ("endcase", Block::Case) => {
                let required = arm.required;
                self.arms[parent].required = self.arms[parent].required.max(required);
                return Some(parent);
            }
            (
                "project_file_if"
                | "project_file_unless"
                | "project_file_path_if"
                | "project_file_path_unless"
                | "line_endings"
                | "no_final_newline"
                | "issue",
                _,
            ) => return Some(current),
            _ => return None,
        };
        self.arms.push(next);
        Some(self.arms.len() - 1)
    }

    fn branch(&self, start: usize) -> Option<String> {
        let at = self.parts.partition_point(|(range, _)| range.end <= start);
        let (range, index) = self.parts.get(at)?;
        if *index == 0 || !range.contains(&start) {
            return None;
        }
        let mut arm = *index;
        let mut tags = Vec::new();
        while arm != 0 && tags.len() < 3 {
            tags.push(self.arms[arm].directive.as_str());
            arm = self.arms[arm].parent;
        }
        if arm != 0 {
            tags.push("…");
        }
        tags.reverse();
        Some(tags.join(" › "))
    }

    fn active(&self, pass: usize) -> Vec<bool> {
        let mut active = vec![true; self.arms.len()];
        for (index, arm) in self.arms.iter().enumerate().skip(1) {
            active[index] = active[arm.parent] && (arm.first..arm.end).contains(&pass);
        }
        active
    }

    /// Sorted, disjoint byte ranges of the original Java source to include
    /// in each parser pass. A shared range can occur in several alternatives.
    pub fn branches(&self) -> impl Iterator<Item = impl Iterator<Item = Range<usize>>> {
        (0..self.arms[0].required).map(move |pass| {
            let active = self.active(pass);
            self.parts
                .iter()
                .filter(move |(_, arm)| active[*arm])
                .map(|(range, _)| range.clone())
        })
    }

    fn mask(&self, pass: usize) -> Result<String> {
        let active = self.active(pass);
        self.java_where(|index| active[index])
    }

    /// Preserve code in all alternatives and replace only directive lines
    /// with whitespace. Highlighting can then use a single best-effort parse.
    ///
    /// # Errors
    /// Returns an error if the byte-preserving projection is not UTF-8.
    pub fn highlighting_input(&self) -> Result<String> {
        self.java_where(|_| true)
    }

    /// Zero-based lines of validated template directives, without line endings.
    pub fn directives(&self) -> impl Iterator<Item = (usize, &'a str)> {
        self.source.lines().enumerate().filter(|(_, line)| {
            line.trim_start_matches('\u{feff}')
                .trim_start()
                .starts_with("{%")
        })
    }

    fn java_where(&self, include: impl Fn(usize) -> bool) -> Result<String> {
        let mut bytes: Vec<_> = self
            .source
            .bytes()
            .map(|b| match b {
                b'\n' | b'\r' => b,
                _ => b' ',
            })
            .collect();
        for (range, index) in &self.parts {
            if include(*index) {
                bytes[range.clone()].copy_from_slice(&self.source.as_bytes()[range.clone()]);
            }
        }
        Ok(String::from_utf8(bytes)?)
    }

    /// Collect declarations across alternative blocks in original file order.
    ///
    /// # Errors
    /// Returns errors from the Java syntax parser.
    pub fn declarations(&self, symbol: Option<&str>) -> Result<Vec<Declaration>> {
        let mut combined = BTreeMap::<(usize, usize), Declaration>::new();
        for pass in 0..self.arms[0].required {
            let text = self.mask(pass)?;
            for item in SourceLanguage::Java.declarations(&text, symbol)? {
                if self.source.get(item.byte_start..item.byte_end) != Some(item.name.as_str()) {
                    continue;
                }
                combined
                    .entry((item.byte_start, item.byte_end))
                    .and_modify(|prev| {
                        if prev.parameters != item.parameters {
                            prev.parameters = None;
                        }
                        if prev.container != item.container {
                            prev.container = None;
                        }
                    })
                    .or_insert(item);
            }
        }
        for declaration in combined.values_mut() {
            declaration.template_branch = self.branch(declaration.byte_start);
        }
        Ok(combined.into_values().collect())
    }
}
