use super::LineCheck;
use super::ReviewTopic::Boundary;
use super::ReviewTopic::Conflict;
use super::ReviewTopic::Console;
use super::ReviewTopic::EmptyCatch;
use super::ReviewTopic::Failure;
use super::ReviewTopic::Guard;
use super::ReviewTopic::LoopWork;
use super::ReviewTopic::SensitiveLog;
use super::ReviewTopic::Tests;
use super::ReviewTopic::Unfinished;
use std::collections::HashSet;

/// Inspect one contiguous change. The caller supplies up to four preceding
/// head lines for detecting repeated work near a loop.
#[must_use]
pub fn inspect_change(
    before: &[&str],
    after: &[&str],
    preceding: &[&str],
    code: bool,
) -> Vec<LineCheck> {
    const ASSERTIONS: &[&str] = &[
        "assert",
        "Assertions.assert",
        "Assert.assert",
        "expect(",
        "verify(",
    ];
    let mut checks = Vec::new();
    let removed = compact(before);
    let added = compact(after);
    let old: HashSet<_> = removed.iter().collect();
    let new: HashSet<_> = added.iter().collect();
    let limits: HashSet<_> = removed.iter().filter_map(|s| boundary_key(s)).collect();
    let new_guard = added.iter().enumerate().any(|(i, _)| is_guard(&added, i));
    for (i, line) in removed.iter().enumerate() {
        if !code || new.contains(line) || comment(line) {
            continue;
        }
        let topic = if starts(line, ASSERTIONS) {
            Tests
        } else if is_guard(&removed, i) && !new_guard {
            Guard
        } else {
            continue;
        };
        checks.push(LineCheck {
            topic,
            on_head: false,
            offset: i,
        });
    }
    for (i, line) in added.iter().enumerate() {
        if old.contains(line) {
            continue;
        }
        let mut flag = |topic| {
            checks.push(LineCheck {
                topic,
                on_head: true,
                offset: i,
            });
        };
        let raw = after[i];
        if raw.starts_with("<<<<<<< ") || raw.starts_with(">>>>>>> ") {
            flag(Conflict);
        }
        if !code {
            continue;
        }
        if (comment(line) && contains(line, &["TODO", "FIXME"]))
            || starts(line, &["todo!(", "unimplemented!("])
        {
            flag(Unfinished);
        }
        if comment(line) {
            continue;
        }
        if boundary_key(line).is_some_and(|key| limits.contains(&key)) {
            flag(Boundary);
        }
        if starts(
            line,
            &["@Disabled", "@Ignore", "#[ignore", "it.skip(", "test.skip("],
        ) {
            flag(Tests);
        }
        if starts(line, &["thrownew", "panic!(", "unreachable!(", "panic("]) {
            flag(Failure);
        }
        if line.contains("catch(")
            && (line.contains("){}")
                || (line.ends_with("){")
                    && added.get(i + 1).is_some_and(|next| next.starts_with('}'))))
        {
            flag(EmptyCatch);
        }
        if is_print(line) || line.contains(".printStackTrace(") {
            flag(Console);
        }
        if sensitive_log(line) {
            flag(SensitiveLog);
        }
        if contains(
            line,
            &[
                "loadFrom",
                "readFile(",
                "Files.read",
                ".collect(",
                ".toList(",
                ".sort(",
                ".findAll(",
            ],
        ) && near_loop(preceding, &after[..i])
        {
            flag(LoopWork);
        }
    }
    checks
}

fn compact(lines: &[&str]) -> Vec<String> {
    lines
        .iter()
        .map(|line| line.split_whitespace().collect::<String>())
        .collect()
}

fn starts(line: &str, prefixes: &[&str]) -> bool {
    prefixes.iter().any(|prefix| line.starts_with(prefix))
}

fn contains(line: &str, patterns: &[&str]) -> bool {
    patterns.iter().any(|pattern| line.contains(pattern))
}

fn comment(line: &str) -> bool {
    starts(line, &["//", "/*", "*"])
}

fn is_print(line: &str) -> bool {
    starts(
        line,
        &[
            "System.out.",
            "System.err.",
            "console.log(",
            "console.debug(",
            "dbg!(",
            "println!(",
            "eprintln!(",
        ],
    )
}

fn sensitive_log(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    (is_print(line) || contains(&lower, &["log.", "logger.", "getlogger().", "tracing::"]))
        && contains(
            &lower,
            &[
                "password",
                "secret",
                "apikey",
                "api_key",
                "authorization",
                "accesstoken",
                "access_token",
                "refresh_token",
                "bearer",
            ],
        )
}

fn near_loop(preceding: &[&str], earlier: &[&str]) -> bool {
    for line in earlier.iter().rev().chain(preceding.iter().rev()).take(4) {
        let trimmed = line.trim_start();
        if trimmed.starts_with('}') {
            return false;
        }
        if starts(
            trimmed,
            &["for ", "for(", "while ", "while(", "foreach ", "foreach("],
        ) {
            return true;
        }
    }
    false
}

fn boundary_key(line: &str) -> Option<String> {
    if !starts(line, &["if(", "while(", "for(", "iflet", "}elseif("])
        || !contains(line, &["<", ">", "==", "!="])
    {
        return None;
    }
    Some(
        line.replace("<=", "<")
            .replace(">=", ">")
            .replace("!=", "=="),
    )
}

fn is_guard(lines: &[String], i: usize) -> bool {
    let line = &lines[i];
    if line.contains('?') && (line.contains("==0") || line.contains("!=0")) && line.contains('/') {
        return true;
    }
    if !starts(line, &["if(", "if!", "iflet", "ifnull"]) {
        return false;
    }
    let exits = ["return", "throw", "continue;", "break;"];
    contains(line, &exits) || lines.get(i + 1).is_some_and(|next| starts(next, &exits))
}

#[cfg(test)]
mod tests;
