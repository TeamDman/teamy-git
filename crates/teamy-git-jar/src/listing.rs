use super::class_file::ClassFile;
use super::class_file::Declaration;
use super::class_file::Member;
use super::constant_pool::Pool;
use super::instructions::instructions;
use super::method_code::Code;
use super::method_code::handlers;
use crate::ClassEvidence;
use eyre::Result;
use std::fmt;
use std::fmt::Write;

const MAX_BYTES: usize = 2 * 1024 * 1024;
const MAX_ROWS: usize = 32_768;

#[derive(Debug, Default)]
pub(super) struct Listing {
    pub text: String,
    pub truncated: bool,
    pub reference_line: Option<usize>,
    rows: usize,
}

impl Listing {
    pub fn line(&mut self, args: fmt::Arguments) {
        if self.truncated {
            return;
        }
        let start = self.text.len();
        // One row is itself bounded by JVM symbol/descriptor lengths.
        let _ = self.text.write_fmt(args);
        if self.text.len() > MAX_BYTES || self.rows >= MAX_ROWS {
            self.text.truncate(start);
            self.text
                .push_str("… output limited · select a method or inspect raw bytes\n");
            self.truncated = true;
            return;
        }
        self.rows += 1;
        self.text.push('\n');
    }

    fn declaration(&mut self, decl: &Declaration) {
        if let Some(signature) = &decl.signature {
            self.line(format_args!("  signature  {signature}"));
        }
        for exception in &decl.exceptions {
            self.line(format_args!("  throws  {exception}"));
        }
    }

    fn class(&mut self, file: &ClassFile, other: Option<&ClassFile>) {
        let class = &file.class;
        self.line(format_args!(
            "class {}  ·  {}.{}  ·  flags 0x{:04x}",
            class.name, file.major, file.minor, class.declaration.flags
        ));
        if let Some(parent) = &class.parent {
            self.line(format_args!("  extends {parent}"));
        }
        for interface in &class.interfaces {
            self.line(format_args!("  implements {interface}"));
        }
        self.declaration(&class.declaration);
        for (key, field) in &file.fields {
            if other.is_some_and(|previous| previous.fields.get(key) == Some(field)) {
                continue;
            }
            self.line(format_args!(
                "field {} {}  ·  flags 0x{:04x}",
                key.name, key.descriptor, field.flags
            ));
            self.declaration(field);
        }
    }

    fn code(&mut self, pool: &Pool, code: &Code, focus: Option<usize>) -> Result<()> {
        self.line(format_args!(
            "  stack {}  ·  locals {}  ·  {} bytes",
            code.stack,
            code.locals,
            code.instructions.len()
        ));
        for instruction in instructions(code.instructions) {
            if self.truncated {
                return Ok(());
            }
            let op = instruction?;
            let note = if let Some((index, tags)) = op.reference() {
                format!("  #{index}  {}", pool.describe(pool.get(index, tags)?)?)
            } else {
                String::new()
            };
            // Listing rows can contain embedded newlines. Count the actual
            // output lines once, when this selected instruction is rendered.
            let at_focus = (focus == Some(op.pc)).then_some(self.text.len());
            let mut chunks = op.bytes.chunks(12);
            let first = chunks.next().unwrap_or_default();
            self.line(format_args!(
                "  {:04}  {:<17} {}{note}",
                op.pc,
                op.mnemonic(),
                hex(first)
            ));
            if let Some(offset) = at_focus
                && !self.truncated
            {
                self.reference_line = Some(self.text[..offset].lines().count() + 1);
            }
            for rest in chunks {
                self.line(format_args!("                          {}", hex(rest)));
            }
        }
        for row in handlers(code.handlers) {
            if self.truncated {
                return Ok(());
            }
            let name = if row.catch == 0 {
                "any"
            } else {
                pool.class(row.catch)?
            };
            self.line(format_args!(
                "  catch #{}  {name}  @{}..{}  -> {}",
                row.catch, row.start, row.end, row.target
            ));
        }
        if !code.lines.is_empty() {
            self.line(format_args!("  LineNumberTable"));
            for line in &code.lines {
                self.line(format_args!("    @{:04}  line {}", line.pc, line.number));
            }
        }
        Ok(())
    }

    fn constants(&mut self, file: &ClassFile, other: &ClassFile) -> Result<()> {
        let mut title = false;
        for (index, value) in file.pool.all().iter().enumerate() {
            if self.truncated {
                break;
            }
            if value.tag != 0 && other.pool.all().get(index) != Some(value) {
                if !title {
                    self.line(format_args!("\nChanged constant pool entries"));
                    title = true;
                }
                self.line(format_args!("  #{index}  {}", file.pool.describe(value)?));
            }
        }
        Ok(())
    }

    pub fn render(
        file: &ClassFile,
        other: Option<&ClassFile>,
        evidence: &ClassEvidence,
        selected: Option<(&str, &str)>,
    ) -> Result<Self> {
        let mut out = Self::default();
        let focus = selected.and_then(|target| {
            evidence
                .methods
                .iter()
                .find(|m| (m.name.as_str(), m.descriptor.as_str()) == target)
                .and_then(|m| m.code_changes.reference_pc())
        });
        out.class(file, other);
        for (key, method) in &file.methods {
            if out.truncated {
                break;
            }
            if !included(key, evidence, selected) {
                continue;
            }
            out.line(format_args!(
                "\nmethod {}{}  ·  flags 0x{:04x}",
                key.name, key.descriptor, method.declaration.flags
            ));
            out.declaration(&method.declaration);
            if let Some(code) = &method.code {
                out.code(&file.pool, code, focus)?;
            }
        }
        if selected.is_none()
            && let Some(other) = other
        {
            out.constants(file, other)?;
        }
        Ok(out)
    }
}

fn included(key: &Member, evidence: &ClassEvidence, selected: Option<(&str, &str)>) -> bool {
    let tuple = (key.name.as_str(), key.descriptor.as_str());
    if let Some(expected) = selected {
        return tuple == expected;
    }
    evidence.methods.is_empty()
        || evidence
            .methods
            .binary_search_by(|e| (e.name.as_str(), e.descriptor.as_str()).cmp(&tuple))
            .is_ok()
}

pub(super) fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 3);
    for (i, byte) in bytes.iter().enumerate() {
        if i != 0 {
            out.push(' ');
        }
        let _ = write!(out, "{byte:02x}");
    }
    out
}
