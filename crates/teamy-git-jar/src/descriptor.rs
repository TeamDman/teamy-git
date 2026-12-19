//! JVM symbolic names and descriptors are part of method identity.
//! Keep overloads separate, including bridge methods with distinct returns.
use eyre::Result;
use eyre::ensure;
use eyre::eyre;

fn plain(name: &str) -> bool {
    !name.is_empty() && !name.contains(['.', ';', '[', '/']) && !name.chars().any(char::is_control)
}

pub(super) fn class_name(name: &str) -> Result<()> {
    ensure!(name.split('/').all(plain), "Invalid JVM class name");
    Ok(())
}

// Returns the number of parameter slots and the remainder of the descriptor.
fn field(text: &str) -> Result<(usize, &str)> {
    let item = text.trim_start_matches('[');
    let dimensions = text.len() - item.len();
    ensure!(dimensions <= 255, "Invalid array dimensionality");
    let (width, tail) = match item.as_bytes().first() {
        Some(b'B' | b'C' | b'F' | b'I' | b'S' | b'Z') => (1, &item[1..]),
        Some(b'D' | b'J') => (2, &item[1..]),
        Some(b'L') => {
            let (name, tail) = item[1..]
                .split_once(';')
                .ok_or_else(|| eyre!("Unterminated JVM object descriptor"))?;
            class_name(name)?;
            (1, tail)
        }
        _ => {
            eyre::bail!("Invalid JVM field type");
        }
    };
    Ok((if dimensions == 0 { width } else { 1 }, tail))
}

pub(super) fn member(name: &str, descriptor: &str, method: bool, is_static: bool) -> Result<()> {
    ensure!(plain(name), "Invalid JVM member name");
    if !method {
        ensure!(
            field(descriptor)?.1.is_empty(),
            "Invalid JVM field descriptor"
        );
        return Ok(());
    }
    ensure!(
        matches!(name, "<init>" | "<clinit>") || !name.contains(['<', '>']),
        "Invalid JVM method name"
    );
    let mut tail = descriptor
        .strip_prefix('(')
        .ok_or_else(|| eyre!("Missing JVM method parameters"))?;
    let mut slots = usize::from(!is_static);
    while !tail.starts_with(')') {
        let (width, rest) = field(tail)?;
        tail = rest;
        slots += width;
        ensure!(slots <= 255, "JVM parameter slot limit exceeded");
    }
    let result = &tail[1..];
    ensure!(
        result == "V" || field(result)?.1.is_empty(),
        "Invalid JVM return descriptor"
    );
    ensure!(
        name != "<init>" || (!is_static && result == "V"),
        "Invalid constructor"
    );
    ensure!(
        name != "<clinit>" || descriptor == "()V",
        "Invalid class initializer"
    );
    Ok(())
}

#[test]
fn requires_distinct_bounded_descriptors() -> Result<()> {
    member("sum", "([[Ljava/lang/String;JI)[[D", true, false)?;
    member("<init>", "()V", true, false)?;
    for d in [
        "V",
        "(I)",
        "([])V",
        "(V)Z",
        "(L;)V",
        "(I)IV",
        "(Ljava.lang.String;)I",
        "()[V",
    ] {
        let _ = member("sum", d, true, true).unwrap_err();
    }
    let _ = member("array", &format!("{}I", "[".repeat(256)), false, false).unwrap_err();
    let _ = member("sum", &format!("({})V", "J".repeat(128)), true, false).unwrap_err();
    Ok(())
}
