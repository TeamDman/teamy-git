fn is_windows_reserved_name(raw: &str) -> bool {
    let upper = raw.to_ascii_uppercase();
    matches!(
        upper.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

pub(super) fn validate(raw: &str) -> eyre::Result<()> {
    eyre::ensure!(
        (1..=64).contains(&raw.len())
            && raw
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
            && !is_windows_reserved_name(raw),
        "invalid identifier"
    );
    Ok(())
}

pub(super) fn generate(prefix: &str) -> eyre::Result<String> {
    use core::fmt::Write;
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).map_err(|err| eyre::eyre!("cannot generate identifier: {err}"))?;
    let mut id = prefix.to_owned();
    for byte in bytes {
        write!(id, "{byte:02x}")?;
    }
    Ok(id)
}
