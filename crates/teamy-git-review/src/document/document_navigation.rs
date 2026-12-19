use super::DocumentBlock;
use super::DocumentBlockKind;
use super::DocumentHeading;
use super::DocumentLink;
use super::SourceLineIndex;
use facet::Facet;
use std::collections::HashMap;

#[derive(Clone, Debug, Default, Facet, PartialEq, Eq)]
pub struct DocumentNavigation {
    pub headings: Vec<DocumentHeading>,
    pub links: Vec<DocumentLink>,
    pub links_truncated: bool,
}

impl DocumentNavigation {
    pub(super) fn index_headings(
        &mut self,
        blocks: &[(usize, DocumentBlock)],
        lines: &SourceLineIndex,
    ) {
        let mut used = HashMap::<String, usize>::new();
        for (block, (offset, passage)) in blocks.iter().enumerate() {
            let DocumentBlockKind::Heading { level } = passage.kind else {
                continue;
            };
            let mut slug = String::new();
            for ch in passage.text.trim().chars() {
                if ch.is_alphanumeric() || ch == '-' || ch == '_' {
                    slug.extend(ch.to_lowercase());
                } else if ch.is_whitespace() {
                    slug.push('-');
                }
            }
            let mut fragment = slug.clone();
            while let Some(current) = used.get_mut(&slug) {
                *current += 1;
                fragment = format!("{slug}-{current}");
                if !used.contains_key(&fragment) {
                    break;
                }
            }
            used.insert(fragment.clone(), 0);
            self.headings.push(DocumentHeading {
                number: self.headings.len() + 1,
                line: lines.line_for_byte(*offset),
                block,
                level,
                text: passage.text.clone(),
                fragment,
            });
        }
    }

    /// Look up a character in the rendered label, including nested code or emphasis.
    #[must_use]
    pub fn link_at(&self, block: usize, character: usize) -> Option<&DocumentLink> {
        let pos = self
            .links
            .partition_point(|link| (link.block, link.start_char) <= (block, character));
        self.links
            .get(pos.checked_sub(1)?)
            .filter(|link| link.block == block && character < link.end_char)
    }
}

#[cfg(test)]
mod tests {
    use crate::document::DocumentContentState;
    use crate::document::ReviewDocument;
    use crate::domain::BlobId;
    use crate::domain::RenderMode;
    use crate::domain::RepoRelativePath;

    fn render(source: &str) -> ReviewDocument {
        ReviewDocument::from_utf8(
            RepoRelativePath::parse("docs/book.md").unwrap(),
            None,
            BlobId::parse("f".repeat(40)).unwrap(),
            source.to_owned(),
            &[],
            &[],
            RenderMode::RenderedMarkdown,
        )
    }

    #[test]
    fn maps_nested_styles_tables_and_reference_links_to_original_bytes() {
        let text = "# Cœur *du* `code`!\r\n\r\nhé [a **bright** `世界`](../two.md#hi)[next](#cœur-du-code)!\n\n| Page | image |\n| --- | --- |\n| [test][go] | ![alt](none) |\n\n[go]: https://example.org\n\n# Cœur du code\n## Cœur du code-1\n# Cœur du code\n";
        let doc = render(text);
        let nav = &doc.navigation;
        assert_eq!(
            nav.headings
                .iter()
                .map(|h| (h.fragment.as_str(), h.level))
                .collect::<Vec<_>>(),
            [
                ("cœur-du-code", 1),
                ("cœur-du-code-1", 1),
                ("cœur-du-code-1-1", 2),
                ("cœur-du-code-2", 1)
            ]
        );
        assert_eq!(nav.links.len(), 3);
        let link = &nav.links[0];
        assert_eq!(link.line, 3);
        assert_eq!(link.label, "a bright 世界");
        assert_eq!(
            link.source_bytes.slice_utf8(text).unwrap(),
            "[a **bright** `世界`](../two.md#hi)"
        );
        assert_eq!(nav.link_at(link.block, link.start_char - 1), None);
        assert_eq!(nav.link_at(link.block, link.end_char - 1), Some(link));
        assert_eq!(nav.link_at(link.block, link.end_char), Some(&nav.links[1]));
        let DocumentContentState::Anchorable { blocks, .. } = &doc.state else {
            panic!()
        };
        let (range, selected) = blocks[link.block]
            .resolve_selection(link.end_char - 2..link.end_char)
            .unwrap();
        assert_eq!(selected, "世界");
        assert_eq!(range.slice_utf8(text).unwrap(), "世界");
        let table = &nav.links[2];
        assert_eq!((table.number, table.line), (3, 7));
        assert_eq!(table.destination, "https://example.org");
        assert_eq!(table.source_bytes.slice_utf8(text).unwrap(), "[test][go]");
        assert_eq!(nav.link_at(table.block, 0), Some(table));
        assert_eq!(nav.link_at(table.block, 4), None);
    }

    #[test]
    fn ignores_images_code_html_and_unrendered_links() {
        let text = "![a](img) `[faux](bar)` <a href='a'>foo</a> [![alt](x)](y) [ok](q.md)\n\n~~~\n[no](x)\n~~~";
        let doc = render(text);
        assert_eq!(doc.navigation.links.len(), 1);
        assert_eq!(doc.navigation.links[0].label, "ok");
    }
}
