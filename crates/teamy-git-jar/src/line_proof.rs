//! Proof by complete byte coverage. Matching disassemblies, source, hashes
//! of selected regions or adjusted line counts are insufficient on their own.
use super::class_file::ClassFile;
use super::class_file::Method;
use super::method_code::Line;

pub(super) fn lines<'a>(method: &'a Method<'_>) -> &'a [Line] {
    method
        .code
        .as_ref()
        .map_or(&[], |code| code.lines.as_slice())
}

pub(super) fn prove(base: &ClassFile, head: &ClassFile) -> Result<usize, &'static str> {
    if base.bytes.len() != head.bytes.len() {
        return Err("Class length changed");
    }
    if base.methods.len() != head.methods.len() {
        return Err("Method count changed");
    }
    let mut ordered: Vec<_> = base.methods.iter().collect();
    ordered.sort_unstable_by_key(|(_, method)| method.offset);
    let mut checked = 0;
    let mut count = 0;
    for (key, before) in ordered {
        let Some(after) = head.methods.get(key) else {
            return Err("Method name or descriptor changed");
        };
        if before.offset != after.offset
            || before.raw.len() != after.raw.len()
            || lines(before).len() != lines(after).len()
        {
            return Err("Method layout or line table count changed");
        }
        for (a, b) in lines(before).iter().zip(lines(after)) {
            if a.pc != b.pc || a.offset != b.offset || a.offset < checked {
                return Err("Line table framing or instruction offset changed");
            }
            if a.number == b.number {
                continue;
            }
            // The reader recorded only two-byte line_number cells within
            // bounded Code attributes. Compare every intervening byte.
            if base.bytes[checked..a.offset] != head.bytes[checked..b.offset] {
                return Err("Bytes outside line numbers changed");
            }
            checked = a.offset + 2;
            count += 1;
        }
    }
    if count == 0 || base.bytes[checked..] != head.bytes[checked..] {
        return Err("Bytes outside line numbers changed");
    }
    Ok(count)
}
