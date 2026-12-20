use super::PickerList;
use crate::domain::MethodCoverage;
use crate::domain::MethodKey;
use crate::operations::ComparedMethod;
use crate::operations::SessionMethodsReport;
use crate::window_ipc::CompareMethodsSnapshot;

#[derive(Debug)]
pub(super) struct ComparedMethods {
    pub report: SessionMethodsReport,
    pub query: String,
    pub coverage: Option<MethodCoverage>,
    pub matching: Vec<usize>,
    pub longest_signature: usize,
    pub list: PickerList,
    pub focus: bool,
}

impl ComparedMethods {
    pub const QUERY_LIMIT: usize = 256;

    pub fn new(
        report: SessionMethodsReport,
        query: String,
        coverage: Option<MethodCoverage>,
        method: Option<&MethodKey>,
    ) -> eyre::Result<Self> {
        let mut out = Self {
            longest_signature: report
                .methods
                .iter()
                .map(|m| m.signature.chars().count())
                .max()
                .unwrap_or_default(),
            report,
            query: String::new(),
            coverage: None,
            matching: Vec::new(),
            list: PickerList::default(),
            focus: true,
        };
        out.select(query, coverage, method)?;
        Ok(out)
    }

    pub fn select(
        &mut self,
        query: String,
        coverage: Option<MethodCoverage>,
        key: Option<&MethodKey>,
    ) -> eyre::Result<()> {
        eyre::ensure!(
            query.chars().count() <= Self::QUERY_LIMIT,
            "Search up to {} characters.",
            Self::QUERY_LIMIT
        );
        let matching = self.report.matching(&query, coverage);
        let position = if let Some(key) = key {
            matching
                .iter()
                .position(|&i| self.report.methods[i].method == *key)
                .ok_or_else(|| {
                    eyre::eyre!("That overload is not in the matching changed methods.")
                })?
        } else {
            0
        };
        self.query = query;
        self.coverage = coverage;
        self.matching = matching;
        self.list = PickerList::at(position);
        self.focus = true;
        Ok(())
    }

    pub fn selected(&self) -> Option<&ComparedMethod> {
        self.matching
            .get(self.list.selected)
            .map(|&i| &self.report.methods[i])
    }

    pub fn snapshot(&self) -> CompareMethodsSnapshot {
        CompareMethodsSnapshot {
            query: self.query.clone(),
            coverage: self.coverage,
            total_methods: self.report.total_methods,
            matching_methods: self.matching.len(),
            changed_classes: self.report.changed_classes,
            method_changes: self.report.method_changes,
            every_count: self.report.every_count,
            selected: self.selected().cloned(),
        }
    }
}
