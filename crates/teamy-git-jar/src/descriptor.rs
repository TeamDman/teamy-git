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

/// Short Java type names for display. Distinct packages can have the same
/// simple name, so matching and selection must still use the full descriptor.
#[must_use]
pub fn readable_descriptor(descriptor: &str) -> Option<String> {
    member("display", descriptor, true, true).ok()?;
    let mut tail = &descriptor[1..];
    let mut args = Vec::new();
    while !tail.starts_with(')') {
        args.push(short_type(&mut tail)?);
    }
    tail = &tail[1..];
    let result = if tail == "V" {
        "void".to_owned()
    } else {
        short_type(&mut tail)?
    };
    Some(format!("({}) → {result}", args.join(", ")))
}

fn short_type(cursor: &mut &str) -> Option<String> {
    let (_, rest) = field(cursor).ok()?;
    let descriptor = &cursor[..cursor.len() - rest.len()];
    let value = descriptor.trim_start_matches('[');
    let name = match value {
        "B" => "byte",
        "C" => "char",
        "D" => "double",
        "F" => "float",
        "I" => "int",
        "J" => "long",
        "S" => "short",
        "Z" => "boolean",
        _ => value
            .strip_prefix('L')?
            .strip_suffix(';')?
            .rsplit('/')
            .next()?,
    };
    let dimensions = descriptor.len() - value.len();
    *cursor = rest;
    Some(format!("{name}{}", "[]".repeat(dimensions)))
}

#[test]
fn readable_signature_handles_arrays_objects_and_return_types() {
    let pretty = readable_descriptor;
    assert_eq!(
        pretty("([[Ljava/lang/String;JI)[[D").as_deref(),
        Some("(String[][], long, int) → double[][]")
    );
    assert_eq!(
        pretty("([Ldemo/Thing$Part;)Z").as_deref(),
        Some("(Thing$Part[]) → boolean")
    );
    assert_eq!(pretty("()V").as_deref(), Some("() → void"));
    for bad in ["", "()VZ", "(V)V", "(Lfoo)I", "(L/;)Z", "(L;)Z"] {
        assert!(pretty(bad).is_none());
    }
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
