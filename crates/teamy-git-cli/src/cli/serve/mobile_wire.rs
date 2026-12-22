use facet::Facet;

#[derive(Debug, Facet)]
pub(super) struct Review {
    pub title: String,
    pub files: Vec<File>,
}

#[derive(Debug, Facet)]
pub(super) struct File {
    pub id: usize,
    pub path: String,
    pub kind: &'static str,
}

#[derive(Debug, Facet)]
pub(super) struct DiffPage<'a> {
    pub path: &'a str,
    pub rows: &'a [&'a Row],
    pub next_offset: Option<usize>,
    pub gaps: Vec<PageGap>,
}

#[derive(Debug, Facet)]
pub(super) struct Row {
    pub kind: &'static str,
    pub base_line: Option<usize>,
    pub head_line: Option<usize>,
    pub text: String,
}

#[derive(Debug, Facet)]
pub(super) struct PageGap {
    pub id: usize,
    pub before: usize,
    pub count: usize,
}

#[derive(Debug, Facet)]
pub(super) struct ContextPage<'a> {
    pub rows: &'a [Row],
    pub next_offset: Option<usize>,
}
