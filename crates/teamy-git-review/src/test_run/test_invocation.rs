use facet::Facet;

/// Exact command line constructed to execute an SFM `GameTest` run.
#[derive(Clone, Debug, PartialEq, Eq, Facet)]
pub struct TestInvocation {
    pub program: String,
    pub args: Vec<String>,
    pub working_dir: String,
}

impl TestInvocation {
    /// Render a single copy-friendly command summary for diagnostics and UI display.
    #[must_use]
    pub fn display_command(&self) -> String {
        let mut parts = Vec::with_capacity(self.args.len() + 1);
        parts.push(quote_arg(&self.program));
        for arg in &self.args {
            parts.push(quote_arg(arg));
        }
        parts.join(" ")
    }
}

fn quote_arg(value: &str) -> String {
    if value.is_empty() || value.chars().any(char::is_whitespace) {
        format!("\"{}\"", value.replace('"', "\\\""))
    } else {
        value.to_owned()
    }
}
