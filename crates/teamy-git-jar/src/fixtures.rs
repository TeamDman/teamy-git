//! Tiny reproducible class files equivalent to javac 17 -g:lines,source.
//! No JDK is needed by the test suite and no archive code is executed.
use eyre::Result;
use std::io::Cursor;
use std::io::Write;
use zip::CompressionMethod;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

fn words(out: &mut Vec<u8>, values: &[u16]) {
    for word in values {
        out.extend(word.to_be_bytes());
    }
}

fn text(out: &mut Vec<u8>, value: &str) {
    out.push(1);
    words(out, &[u16::try_from(value.len()).unwrap()]);
    out.extend(value.bytes());
}

fn start(name: &str, symbols: &[&str], count: u16) -> Vec<u8> {
    let mut out = Vec::new();
    words(
        &mut out,
        &[
            0xcafe,
            0xbabe,
            0,
            61,
            11 + u16::try_from(symbols.len()).unwrap(),
        ],
    );
    // #1 = Object.<init>:()V, #7 = this class.
    out.extend([10, 0, 2, 0, 3, 7, 0, 4, 12, 0, 5, 0, 6]);
    for value in ["java/lang/Object", "<init>", "()V"] {
        text(&mut out, value);
    }
    out.extend([7, 0, 8]);
    text(&mut out, &format!("demo/{name}"));
    for value in ["Code", "LineNumberTable"] {
        text(&mut out, value);
    }
    for symbol in symbols {
        text(&mut out, symbol);
    }
    words(&mut out, &[0x31, 7, 2, 0, 0, count]);
    out
}

fn method(
    out: &mut Vec<u8>,
    definition: [u16; 3],
    limits: [u16; 2],
    code: &[u8],
    lines: &[(u16, u16)],
) {
    let size = u16::try_from(code.len()).unwrap();
    let count = u16::try_from(lines.len()).unwrap();
    let table = 2 + 4 * count;
    words(out, &definition);
    words(
        out,
        &[1, 9, 0, 18 + size + table, limits[0], limits[1], 0, size],
    );
    out.extend(code);
    words(out, &[0, 1, 10, 0, table, count]);
    for &(pc, line) in lines {
        words(out, &[pc, line]);
    }
}

fn constructor(out: &mut Vec<u8>, line: u16) {
    method(
        out,
        [1, 5, 6],
        [1, 1],
        &[0x2a, 0xb7, 0, 1, 0xb1],
        &[(0, line)],
    );
}

/// A banner moves three source positions by one line.
#[must_use]
pub fn shifted(head: bool) -> Vec<u8> {
    shifted_by(u16::from(head))
}

fn shifted_by(delta: u16) -> Vec<u8> {
    let mut out = start(
        "Shifted",
        &["convert", "(I)I", "SourceFile", "Shifted.java"],
        2,
    );
    constructor(&mut out, 2 + delta);
    method(
        &mut out,
        [9, 11, 12],
        [2, 2],
        &[0x1a, 5, 0x60, 0x3c, 0x1b, 6, 0x68, 0xac],
        &[(0, 4 + delta), (4, 5 + delta)],
    );
    words(&mut out, &[1, 13, 0, 2, 14]);
    out
}

/// Only `value(int)` changes, `value()` continues to return 42.
#[must_use]
pub fn counter(head: bool) -> Vec<u8> {
    counter_with_iconst(4 + u8::from(head))
}

fn counter_with_iconst(op: u8) -> Vec<u8> {
    let mut out = start(
        "Counter",
        &["value", "(I)I", "()I", "SourceFile", "Counter.java"],
        3,
    );
    constructor(&mut out, 2);
    method(
        &mut out,
        [9, 11, 12],
        [2, 1],
        &[0x1a, op, 0x60, 0xac],
        &[(0, 4)],
    );
    method(&mut out, [9, 11, 13], [1, 0], &[0x10, 42, 0xac], &[(0, 7)]);
    words(&mut out, &[1, 14, 0, 2, 15]);
    out
}

/// The zero-argument overload uses ldc with a pinned integer constant.
/// Set reindex to insert an unrelated slot before the referenced one.
/// # Panics
/// If the shared Counter fixture loses its integer method or source attribute.
#[must_use]
pub fn literal_counter(literal: u8, reindex: bool) -> Vec<u8> {
    let mut bytes = counter(false);
    let pos = bytes
        .windows(3)
        .position(|w| w == [0x10, 42, 0xac])
        .expect("value()");
    let end = bytes
        .windows(12)
        .position(|w| w == b"Counter.java")
        .expect("source")
        + 12;
    let index = 16 + u8::from(reindex);
    bytes[pos..pos + 2].copy_from_slice(&[0x12, index]);
    bytes[9] = index + 1;
    bytes.splice(end..end, [3, 0, 0, 0, literal]);
    if reindex {
        bytes.splice(end..end, [3, 0, 0, 0, 255]);
    }
    bytes
}

/// # Errors
/// Returns ZIP encoding errors while creating a fixture in memory.
pub fn jar(entries: &[(&str, &[u8])]) -> Result<Vec<u8>> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for &(path, data) in entries {
        zip.start_file(path, options)?;
        zip.write_all(data)?;
    }
    Ok(zip.finish()?.into_inner())
}

/// # Errors
/// Returns ZIP encoding errors for the small JVM review fixture.
pub fn review_jar(head: bool) -> Result<Vec<u8>> {
    let config = if head {
        b"{\"offset\": 2}\r\n"
    } else {
        b"{\"offset\": 1}\r\n"
    };
    jar(&[
        ("demo/Counter.class", &counter(head)),
        ("demo/Shifted.class", &shifted(head)),
        ("assets/config.json", config),
        ("assets/notice.txt", b"unchanged file"),
    ])
}

/// A second build target. Adds three instead of two, with a two-line banner.
/// # Errors
/// Returns ZIP encoding errors for the updated small JVM fixture.
pub fn variant_jar() -> Result<Vec<u8>> {
    jar(&[
        ("demo/Counter.class", &counter_with_iconst(6)),
        ("demo/Shifted.class", &shifted_by(2)),
        ("assets/config.json", b"{\"offset\": 3}\r\n"),
        ("assets/notice.txt", b"unchanged file"),
    ])
}

#[cfg(test)]
pub(crate) fn catching(class: &str, slot: u16, end_pc: u16) -> Vec<u8> {
    // Add a pair of duplicate Class constants before the header.
    let mut bytes = start("Handler", &["run", "()I", class], 1);
    bytes[7] = 49; // No StackMapTable needed for this fixture.
    bytes[9] = 16;
    let location = bytes.len() - 12;
    bytes.splice(location..location, [7, 0, 13, 7, 0, 13]);
    words(&mut bytes, &[9, 11, 12, 1, 9, 0, 26, 1, 0, 0, 6]);
    // Return 42. Catch the given type and return 0.
    bytes.extend([0x10, 42, 0xac, 0x57, 3, 0xac]);
    words(&mut bytes, &[1, 0, end_pc, 3, slot, 0, 0]);
    bytes
}
