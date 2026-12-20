//! JVM symbolic names and descriptors are part of method identity.
//! Keep overloads separate, including bridge methods with distinct returns.
use eyre::Result;
use eyre::ensure;
use eyre::eyre;
use std::collections::BTreeMap;
use std::collections::BTreeSet;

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
    render(descriptor, &BTreeSet::new())
}

/// Label a whole list before filtering it. Qualify just the types for which
/// the simple name alone wouldn't identify the class. Include array elements
/// and return types, even for methods with the same parameter list.
#[must_use]
pub fn readable_descriptors<'a>(descriptors: impl Iterator<Item = &'a str> + Clone) -> Vec<String> {
    let mut first = BTreeMap::new();
    let mut ambiguous = BTreeSet::new();
    for descriptor in descriptors.clone() {
        // Each ';' ends an object type, whose first 'L' follows only primitive
        // types, array markers or parentheses. Further 'L's belong to its name.
        for part in descriptor.split_terminator(';') {
            if let Some((_, name)) = part.split_once('L') {
                let short = simple(name);
                if let Some(prev) = first.insert(short, name)
                    && prev != name
                {
                    ambiguous.insert(short);
                }
            }
        }
    }
    descriptors
        .map(|d| render(d, &ambiguous).unwrap_or_else(|| d.to_owned()))
        .collect()
}

fn simple(name: &str) -> &str {
    name.rsplit_once('/').map_or(name, |(_, short)| short)
}

fn render(descriptor: &str, ambiguous: &BTreeSet<&str>) -> Option<String> {
    member("display", descriptor, true, true).ok()?;
    let mut tail = &descriptor[1..];
    let mut args = Vec::new();
    while !tail.starts_with(')') {
        args.push(display_type(&mut tail, ambiguous)?);
    }
    tail = &tail[1..];
    let result = if tail == "V" {
        "void".to_owned()
    } else {
        display_type(&mut tail, ambiguous)?
    };
    Some(format!("({}) → {result}", args.join(", ")))
}

fn display_type(cursor: &mut &str, ambiguous: &BTreeSet<&str>) -> Option<String> {
    let (_, rest) = field(cursor).ok()?;
    let descriptor = &cursor[..cursor.len() - rest.len()];
    let value = descriptor.trim_start_matches('[');
    let qualified;
    let name = match value {
        "B" => "byte",
        "C" => "char",
        "D" => "double",
        "F" => "float",
        "I" => "int",
        "J" => "long",
        "S" => "short",
        "Z" => "boolean",
        _ => {
            let path = value.strip_prefix('L')?.strip_suffix(';')?;
            let short = simple(path);
            if ambiguous.contains(short) {
                qualified = path.replace('/', ".");
                &qualified
            } else {
                short
            }
        }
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
fn overloaded_types_keep_only_the_packages_needed_to_tell_them_apart() {
    let examples = [
        "(Lorg/dir/Path;[Lnet/forge/config/ModConfig;)Ljava/util/List;",
        "(Lorg/dir/Path;[Lnet/neo/config/ModConfig;)Ljava/util/List;",
        "()Lnet/neo/config/ModConfig;",
        "()LModConfig;",
        "([[Lpkg/Logger$Level;)V",
        "bad",
    ];
    assert_eq!(
        readable_descriptors(examples.into_iter()),
        [
            "(Path, net.forge.config.ModConfig[]) → List",
            "(Path, net.neo.config.ModConfig[]) → List",
            "() → net.neo.config.ModConfig",
            "() → ModConfig",
            "(Logger$Level[][]) → void",
            "bad"
        ]
    );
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
