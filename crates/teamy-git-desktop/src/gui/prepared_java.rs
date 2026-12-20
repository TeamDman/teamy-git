use super::PendingScreen;
use super::PendingWork;
use super::ReviewWindowState;
use super::Screen;
use crate::document::ReviewDocument;
use crate::domain::ClassSelection;
use crate::domain::ClassView;
use crate::domain::JavaSourceStatus;
use crate::domain::Revision;
use crate::git_review::GitReviewReader;
use crate::operations::JavaClassSource;
use crate::operations::OperationError;
use eframe::egui::Context;
use std::sync::Arc;

#[derive(Debug)]
pub(super) struct PreparedJava {
    revision: Revision,
    source: Arc<JavaClassSource>,
    document: ReviewDocument,
}

impl ReviewWindowState {
    pub(super) fn java_status(&self) -> Option<Box<JavaSourceStatus>> {
        self.document.as_ref()?.class.as_ref()?.source.clone()
    }

    pub(super) fn cached_java(&self) -> Option<&Arc<JavaClassSource>> {
        let source = self.java_source.as_ref()?;
        source
            .matches(&self.current_file()?.entry())
            .then_some(source)
    }

    pub(super) fn class_action(
        &mut self,
        ctx: &Context,
        selection: ClassSelection,
        revision: Revision,
    ) -> Result<Option<PendingScreen>, OperationError> {
        self.require_view(revision)?;
        if selection.view != ClassView::Source {
            self.select_class(&selection)?;
            return Ok(None);
        }
        let file = self
            .current_file()
            .filter(|f| f.jar.as_ref().is_some_and(|j| j.kind.is_class()))
            .ok_or_else(|| OperationError::InvalidInput {
                detail: "Choose a changed .class entry in a JAR review.".into(),
            })?
            .entry();
        let review = self.session.source.clone();
        let store = self.store.clone();
        let cached = self.cached_java().cloned();
        let label = if cached.is_some() {
            "Preparing Java diff…"
        } else {
            "Decompiling this class with Vineflower…"
        };
        let task = PendingWork::java(ctx, label, move |cancel| {
            let source = if let Some(cache) = cached {
                cache
            } else {
                let reader = GitReviewReader::open_source(&review)?;
                Arc::new(JavaClassSource::load(
                    &store, &reader, file, &selection, cancel,
                )?)
            };
            let mut document = source.document(&selection, true)?;
            if let Some(diff) = document.source_diff.as_mut() {
                diff.mark_inline_edits();
            }
            Ok(Screen::Java(Box::new(PreparedJava {
                revision,
                source,
                document,
            })))
        });
        Ok(Some(task))
    }

    pub(super) fn finish_java(&mut self, ready: PreparedJava) -> Result<(), OperationError> {
        self.require_view(ready.revision)?;
        if self
            .current_file()
            .is_none_or(|f| !ready.source.matches(&f.entry()))
        {
            return Err(OperationError::InvalidInput {
                detail: "The selected class changed while Java was being prepared.".into(),
            });
        }
        self.java_source = Some(ready.source);
        self.replace_document(Some(ready.document));
        Ok(())
    }
}
