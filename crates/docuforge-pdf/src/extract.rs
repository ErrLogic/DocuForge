use std::{
    collections::{HashMap, HashSet, hash_map::Entry},
    io,
    ops::RangeInclusive,
    path::{Path, PathBuf},
};

use lopdf::{Document, Object, ObjectId, dictionary};

use crate::{MAX_TOTAL_INPUT_BYTES, PageSelection, load_source, save_new};

/// A failure while extracting a range of PDF pages.
#[derive(Debug, thiserror::Error)]
pub enum ExtractError {
    /// The selection must be a nonempty, one-based range within the document.
    #[error("page range {start}–{end} is outside the valid range 1–{pages}")]
    InvalidRange {
        /// First selected page.
        start: u32,
        /// Last selected page.
        end: u32,
        /// Page count of the source document.
        pages: u32,
    },
    /// The source could not be loaded or its page tree is invalid.
    #[error("invalid PDF {path:?}: {reason}")]
    Input {
        /// Source file.
        path: PathBuf,
        /// Validation failure.
        reason: String,
    },
    /// The destination could not be created.
    #[error("cannot write {path:?}: {source}")]
    Output {
        /// Requested destination.
        path: PathBuf,
        /// Underlying write failure.
        source: io::Error,
    },
}

const MAX_PAGE_TREE_DEPTH: usize = 256;

/// Extract an inclusive range of one-based page numbers in source order.
///
/// Inherited page attributes remain available. Document-level metadata,
/// bookmarks and attachments are omitted. An existing destination is preserved.
pub fn extract_pages(
    input: &Path,
    selection: RangeInclusive<u32>,
    output: &Path,
) -> Result<usize, ExtractError> {
    let (source, root, count) = load_page_source(input)?;
    if selection.is_empty() || *selection.start() == 0 || *selection.end() > count {
        return Err(ExtractError::InvalidRange {
            start: *selection.start(),
            end: *selection.end(),
            pages: count,
        });
    }

    write_page_range(source, root, count, selection, input, output)
}

/// Extract distinct selected pages in the order they appear in the source PDF.
///
/// Numbering starts at one. An existing destination is preserved.
pub fn extract_selection(
    input: &Path,
    selection: &PageSelection,
    output: &Path,
) -> Result<usize, ExtractError> {
    let (source, root, count) = load_page_source(input)?;
    if let Some((start, end)) = selection.out_of_bounds(count) {
        return Err(ExtractError::InvalidRange {
            start,
            end,
            pages: count,
        });
    }

    write_selected_pages(
        source,
        root,
        count,
        |page| selection.contains(page),
        input,
        output,
    )
}

pub(super) fn load_page_source(input: &Path) -> Result<(Document, ObjectId, u32), ExtractError> {
    let invalid = |reason| ExtractError::Input {
        path: input.to_path_buf(),
        reason,
    };
    let mut budget = MAX_TOTAL_INPUT_BYTES;
    let source = load_source(input, &mut budget).map_err(invalid)?;
    let pages = source.get_pages();
    let count = pages.len() as u32;
    if count == 0 {
        return Err(invalid("the document contains no readable pages".into()));
    }
    let root = source
        .catalog()
        .and_then(|catalog| catalog.get(b"Pages"))
        .and_then(Object::as_reference)
        .map_err(|error| invalid(error.to_string()))?;
    let root_pages = source
        .get_dictionary(root)
        .map_err(|error| invalid(error.to_string()))?;
    if root_pages.get(b"Count").and_then(Object::as_i64).ok() != Some(i64::from(count))
        || root_pages.has(b"Parent")
    {
        return Err(invalid("invalid root page tree".into()));
    }

    // lopdf follows parent links while deleting a page. Validate them first so
    // a malformed PDF with a cyclic link cannot leave the worker looping.
    let mut children_by_parent = HashMap::new();
    for &page in pages.values() {
        let mut node = page;
        for _ in 0..MAX_PAGE_TREE_DEPTH {
            if node == root {
                break;
            }
            let parent = source
                .get_dictionary(node)
                .and_then(|dict| dict.get(b"Parent"))
                .and_then(Object::as_reference)
                .map_err(|error| invalid(error.to_string()))?;
            let children = match children_by_parent.entry(parent) {
                Entry::Occupied(entry) => entry.into_mut(),
                Entry::Vacant(entry) => {
                    let kids = source
                        .get_dictionary(parent)
                        .and_then(|dict| dict.get(b"Kids"))
                        .and_then(Object::as_array)
                        .map_err(|error| invalid(error.to_string()))?;
                    let children: Result<HashSet<_>, _> =
                        kids.iter().map(Object::as_reference).collect();
                    entry.insert(children.map_err(|error| invalid(error.to_string()))?)
                }
            };
            if !children.contains(&node) {
                return Err(invalid("inconsistent page tree".into()));
            }
            node = parent;
        }
        if node != root {
            return Err(invalid("page tree is cyclic or too deep".into()));
        }
    }

    Ok((source, root, count))
}

pub(super) fn write_page_range(
    source: Document,
    root: ObjectId,
    count: u32,
    selection: RangeInclusive<u32>,
    input: &Path,
    output: &Path,
) -> Result<usize, ExtractError> {
    write_selected_pages(
        source,
        root,
        count,
        |page| selection.contains(&page),
        input,
        output,
    )
}

fn write_selected_pages(
    mut source: Document,
    root: ObjectId,
    count: u32,
    selected_page: impl Fn(u32) -> bool,
    input: &Path,
    output: &Path,
) -> Result<usize, ExtractError> {
    let invalid = |reason| ExtractError::Input {
        path: input.to_path_buf(),
        reason,
    };
    let remove: Vec<_> = (1..=count).filter(|&page| !selected_page(page)).collect();
    let selected = count as usize - remove.len();
    let catalog = source.add_object(dictionary! { "Type" => "Catalog", "Pages" => root });
    source.trailer = dictionary! { "Root" => catalog };
    source.delete_pages(&remove);
    source.prune_objects();
    if source.page_iter().count() != selected {
        return Err(invalid("could not preserve the selected page tree".into()));
    }

    save_new(&mut source, output).map_err(|source| ExtractError::Output {
        path: output.to_path_buf(),
        source,
    })?;
    Ok(selected)
}
