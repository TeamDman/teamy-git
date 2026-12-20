use super::CommitSummary;
use crate::domain::RevisionKind;

/// Every word must match the same reference or commit. A commit's words
/// may occur in different fields, for instance the author and the subject.
#[derive(Debug)]
pub struct RevisionFilter {
    terms: Vec<String>,
}

impl RevisionFilter {
    #[must_use]
    pub fn new(query: &str) -> Self {
        Self {
            terms: query.split_whitespace().map(str::to_lowercase).collect(),
        }
    }

    #[must_use]
    pub fn reference(&self, full_name: &str) -> bool {
        if self.terms.is_empty() {
            return true;
        }
        let name = full_name.to_lowercase();
        self.terms.iter().all(|term| name.contains(term))
    }

    #[must_use]
    pub fn commit(&self, commit: &CommitSummary) -> bool {
        if self.terms.is_empty() {
            return true;
        }
        let subject = commit.subject.to_lowercase();
        let author = commit.author.to_lowercase();
        self.terms.iter().all(|term| {
            subject.contains(term) || author.contains(term) || commit.id.as_str().contains(term)
        })
    }
}

impl super::RepoInspectReport {
    /// Filter the loaded page without moving its first-parent cursor.
    /// Reference-only searches already have the complete set of names.
    #[must_use]
    pub fn filtered(mut self, kind: RevisionKind, query: &str) -> Self {
        let filter = RevisionFilter::new(query);
        self.references
            .retain(|name| kind.includes(RevisionKind::reference(name)) && filter.reference(name));
        if kind.includes(RevisionKind::Commit) {
            self.commits.retain(|commit| filter.commit(commit));
        } else {
            self.commits.clear();
            self.next = None;
        }
        self
    }
}

#[test]
fn words_can_match_across_fields_but_must_all_be_present() {
    use crate::domain::GitObjectId;
    let commit = CommitSummary {
        id: GitObjectId::parse("ab".repeat(20)).unwrap(),
        subject: "Fix screen capture".into(),
        author: "Renée".into(),
        committed_at: 0,
    };
    assert!(RevisionFilter::new("  CAPture   renÉe ABAB ").commit(&commit));
    assert!(!RevisionFilter::new("fix cursor").commit(&commit));
    assert!(RevisionFilter::new("1.21 4.34").reference("refs/tags/4.34.0-1.21.1"));
    assert!(!RevisionFilter::new("1.21 4.34").reference("refs/tags/4.34.0-1.20.1"));
    assert_eq!(
        RevisionKind::reference("refs/remotes/origin/main"),
        RevisionKind::Remote
    );
    assert_eq!(
        RevisionKind::reference("refs/heads/release/tags"),
        RevisionKind::Branch
    );
}
