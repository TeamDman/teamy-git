use crate::domain::CatchChange;
use crate::domain::MethodEvidence;
use crate::domain::MethodKind;

pub(super) fn kind_label(kind: MethodKind) -> &'static str {
    match kind {
        MethodKind::Added => "Added",
        MethodKind::Removed => "Removed",
        MethodKind::Bytecode => "Bytecode",
        MethodKind::Signature => "Signature",
        MethodKind::LineNumbersOnly => "Line numbers",
        MethodKind::ReferencedConstant => "Constant ref.",
        MethodKind::Unclassified => "Unclassified",
    }
}

pub(super) fn catch_label(change: Option<CatchChange>) -> &'static str {
    match change {
        Some(CatchChange::DifferentType) => "Catch type changed",
        Some(CatchChange::Layout) => "Handler layout changed",
        Some(CatchChange::Reindexed) => "Catch indices · same types",
        None => "",
    }
}

pub(super) fn method_label(method: &MethodEvidence) -> &'static str {
    let code = &method.code_changes;
    match &code.pool_indices_only {
        Some(index) if index.same_symbols() => "Indices · same symbols",
        Some(index) if index.changed_symbols > 0 => "Indices · changed symbols",
        Some(_) => "Indices · unresolved",
        None if !code.instructions && code.catch_change.is_some() => catch_label(code.catch_change),
        None => kind_label(method.kind),
    }
}

pub(super) fn summary(method: &MethodEvidence) -> String {
    let code = &method.code_changes;
    let catch = catch_label(code.catch_change);
    let label = match method.kind {
        MethodKind::LineNumbersOnly => {
            return format!(
                "Only line numbers changed   ·   {} in method",
                method.proven_line_cells
            );
        }
        MethodKind::Bytecode if code.instructions && code.pool_indices_only.is_none() => {
            "Instruction bytes changed"
        }
        MethodKind::ReferencedConstant if catch.is_empty() => "Referenced constant changed",
        _ => method_label(method),
    };
    let show_catch = !catch.is_empty() && label != catch;
    let label = code
        .reference_pc()
        .map_or_else(|| label.to_owned(), |pc| format!("{label}   ·   @{pc:04}"));
    if show_catch {
        format!("{label}   ·   {catch}")
    } else {
        label
    }
}

pub(super) fn method_detail(method: &MethodEvidence) -> String {
    let code = &method.code_changes;
    let mut lines = vec![summary(method)];
    if let Some(indices) = &code.pool_indices_only {
        lines.push(format!(
            "Only constant pool indices differ in the instruction bytes. {} of {} indices changed.\n{} changed symbols, {} unresolved bootstrap references.",
            indices.changed_indices,
            indices.references,
            indices.changed_symbols,
            indices.unresolved_bootstraps
        ));
    }
    if let Some(catch) = code.catch_change {
        lines.push(
            match catch {
                CatchChange::DifferentType => {
                    "The same protected range now catches a different type."
                }
                CatchChange::Layout => {
                    "The number of handlers, their ranges or destinations changed."
                }
                CatchChange::Reindexed => {
                    "Catch indices differ. All caught types, ranges and destinations match."
                }
            }
            .into(),
        );
    }
    if method.declaration_changed && method.kind == MethodKind::Bytecode {
        lines.push("The declaration also changed.".into());
    }
    lines.join("\n")
}
