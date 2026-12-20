use crate::domain::CatchChange;
use crate::domain::MethodEvidence;
use crate::domain::MethodKind;

pub(super) fn summary(method: &MethodEvidence) -> String {
    let code = &method.code_changes;
    let catch = code.catch_change.map_or("", CatchChange::label);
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
        _ => code.label(method.kind),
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
