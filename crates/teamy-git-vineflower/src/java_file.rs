//! Vineflower appends a text token dump to the selected file. Only consume
//! declarations for the exact input owner. References and same-name overloads
//! must never select a source range by themselves.
use eyre::Result;
use eyre::ensure;
use eyre::eyre;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JavaFile {
    pub text: String,
    pub methods: Vec<MethodToken>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MethodToken {
    pub name: String,
    pub descriptor: String,
    /// One-based coordinates in UTF-16 code units. End is exclusive.
    pub line: usize,
    pub column: usize,
    pub end_column: usize,
}

impl JavaFile {
    pub(super) fn parse(body: &str, owner: &str) -> Result<Self> {
        let normalized = body.replace("\r\n", "\n");
        let (java, metadata) = normalized
            .trim_end_matches('\n')
            .strip_suffix("\n*/")
            .and_then(|parts| parts.rsplit_once("\n/*\nTokens:\n"))
            .ok_or_else(|| eyre!("Missing or truncated Vineflower token map."))?;
        ensure!(
            !java.trim().is_empty() && java.trim_end() != "null",
            "Vineflower returned no Java."
        );
        ensure!(
            java.len() <= 1024 * 1024 && java.lines().count() <= 32_768,
            "Vineflower output exceeds the source limit."
        );
        let mut text = java.trim_end_matches('\n').to_owned();
        text.push('\n');
        let methods: Vec<_> = metadata
            .lines()
            .filter_map(|line| MethodToken::parse(line, owner))
            .take(8193)
            .collect();
        ensure!(
            methods.len() <= 8192,
            "Too many method declarations in Vineflower output."
        );
        Ok(Self { text, methods })
    }
}

impl MethodToken {
    fn parse(line: &str, owner: &str) -> Option<Self> {
        let (location, identity) = line
            .strip_prefix('(')?
            .split_once(") method [declaration] ")?;
        let (start, end) = location.split_once(", ")?;
        let (row, column) = start.split_once(':')?;
        let (end_row, end_column) = end.split_once(':')?;
        if row != end_row {
            return None;
        }
        let key = identity.strip_prefix(owner)?.strip_prefix('#')?;
        let (name, descriptor) = key.split_at(key.find('(')?);
        if name.is_empty() || !descriptor.contains(')') {
            return None;
        }
        let token = Self {
            name: name.to_owned(),
            descriptor: descriptor.to_owned(),
            line: row.parse().ok()?,
            column: column.parse().ok()?,
            end_column: end_column.parse().ok()?,
        };
        (token.line > 0 && token.column > 0 && token.end_column > token.column).then_some(token)
    }
}

#[test]
fn maps_only_the_expected_owners_declarations() {
    let data = "class A {}\n\n/*\nTokens:\n(2:8, 2:11) method [declaration] test/A#foo(I)I\n(3:8, 3:11) method [reference] test/A#foo()I\n(4:8, 4:11) method [declaration] test/AB#foo()I\n(5:8, 5:11) method [declaration] test/A#foo()I\n*/\n";
    let source = JavaFile::parse(data, "test/A").unwrap();
    assert_eq!(source.text, "class A {}\n");
    assert_eq!(source.methods.len(), 2);
    assert_eq!(source.methods[0].descriptor, "(I)I");
    assert_eq!(source.methods[1].line, 5);
    assert_eq!(source.methods[1].descriptor, "()I");
    let _ = JavaFile::parse(&data[..data.len() - 3], "test/A").unwrap_err();
}
