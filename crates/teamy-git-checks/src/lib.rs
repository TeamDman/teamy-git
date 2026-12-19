//! Evidence for review questions, extracted from individual changed runs.
//! No file reads, model calls, build scripts or language servers.
#![forbid(unsafe_code)]
mod line_check;
mod review_topic;
mod rules;
pub use line_check::LineCheck;
pub use review_topic::ReviewTopic;
pub use rules::inspect_change;

#[must_use]
pub fn supports_code_checks(extension: &str) -> bool {
    matches!(
        extension.to_ascii_lowercase().as_str(),
        "java"
            | "kt"
            | "rs"
            | "ts"
            | "tsx"
            | "js"
            | "jsx"
            | "mjs"
            | "cs"
            | "go"
            | "c"
            | "h"
            | "cpp"
            | "hpp"
    )
}
