//! Short symbolic annotations next to the actual instruction bytes.
use super::constant_pool::Constant;
use super::constant_pool::Pool;
use super::listing::hex;
use eyre::Result;

fn preview(text: &str) -> String {
    let mut chars = text.escape_debug();
    let mut result: String = chars.by_ref().take(160).collect();
    if chars.next().is_some() {
        result.push('…');
    }
    result
}

fn literal(c: &Constant) -> String {
    if let Some(text) = c.text.as_deref() {
        preview(text)
    } else {
        let prefix = &c.bytes[..c.bytes.len().min(24)];
        format!(
            "<unpaired UTF-16 · {} bytes · {}{}>",
            c.bytes.len(),
            hex(prefix),
            if prefix.len() < c.bytes.len() {
                " …"
            } else {
                ""
            }
        )
    }
}

impl Pool<'_> {
    fn label(&self, index: u16) -> Result<String> {
        Ok(preview(self.utf8(index)?))
    }

    fn member(&self, index: u16) -> Result<String> {
        let name_type = self.get(index, &[12])?;
        Ok(format!(
            "{} {}",
            self.label(name_type.index(0))?,
            self.label(name_type.index(2))?
        ))
    }

    pub fn describe(&self, c: &Constant) -> Result<String> {
        let bytes = c.bytes;
        Ok(match c.tag {
            1 => format!("Utf8 {}", literal(c)),
            3 => format!("int {}", i32::from_be_bytes(bytes.try_into()?)),
            4 => format!(
                "float {} [0x{:08x}]",
                f32::from_be_bytes(bytes.try_into()?),
                u32::from_be_bytes(bytes.try_into()?)
            ),
            5 => format!("long {}", i64::from_be_bytes(bytes.try_into()?)),
            6 => format!(
                "double {} [0x{:016x}]",
                f64::from_be_bytes(bytes.try_into()?),
                u64::from_be_bytes(bytes.try_into()?)
            ),
            7 => format!("class {}", self.label(c.index(0))?),
            8 => format!("\"{}\"", literal(self.get(c.index(0), &[1])?)),
            9..=11 => format!(
                "{}.{}",
                preview(self.class(c.index(0))?),
                self.member(c.index(2))?
            ),
            12 => format!("{} {}", self.label(c.index(0))?, self.label(c.index(2))?),
            15 => format!("handle {} #{}", bytes[0], c.index(1)),
            16 => format!("type {}", self.label(c.index(0))?),
            17 | 18 => format!("bootstrap {} · {}", c.index(0), self.member(c.index(2))?),
            19 => format!("module {}", self.label(c.index(0))?),
            20 => format!("package {}", self.label(c.index(0))?),
            _ => String::new(),
        })
    }
}
