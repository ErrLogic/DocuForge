use std::{
    fs, io,
    num::NonZeroU32,
    path::{Path, PathBuf},
};

use crate::{
    ExtractError,
    extract::{load_page_source, write_page_range},
};

const MAX_PARTS: u32 = 256;
const MAX_OUTPUT_BYTES: u64 = 512 * 1024 * 1024;

/// A failure while splitting a PDF.
#[derive(Debug, thiserror::Error)]
pub enum SplitError {
    /// The source could not be read or a part could not be written.
    #[error(transparent)]
    Pdf(#[from] ExtractError),
    /// The requested split would create more files than the operation allows.
    #[error("the split would create {0} files; increase pages per file to stay within {MAX_PARTS}")]
    TooManyParts(u32),
    /// The combined part sizes exceeded the output budget.
    #[error("split results exceed the combined output limit of 512 MiB")]
    OutputLimit,
    /// The destination directory or one of its files was inaccessible.
    #[error("cannot access split output at {path:?}: {source}")]
    Output {
        /// The affected path.
        path: PathBuf,
        /// The underlying filesystem error.
        source: io::Error,
    },
}

/// A completed split and the directory containing its ordered parts.
#[derive(Debug)]
pub struct SplitOutput {
    /// The newly created directory containing the PDFs.
    pub directory: PathBuf,
    /// The number of PDFs written.
    pub parts: u32,
}

/// Split the source into consecutive groups of up to `pages_per_file` pages.
///
/// Creates a unique directory inside `destination`. Part names sort in source
/// order. If writing fails, the new directory and its partial results are removed.
pub fn split_pdf(
    input: &Path,
    pages_per_file: NonZeroU32,
    destination: &Path,
) -> Result<SplitOutput, SplitError> {
    let (document, root, page_count) = load_page_source(input)?;
    let chunk_size = pages_per_file.get();
    let parts = page_count.div_ceil(chunk_size);
    if parts > MAX_PARTS {
        return Err(SplitError::TooManyParts(parts));
    }

    let directory = tempfile::Builder::new()
        .prefix("docuforge-split-")
        .tempdir_in(destination)
        .map_err(|source| SplitError::Output {
            path: destination.to_path_buf(),
            source,
        })?;

    let mut output_bytes = 0;
    for part in 0..parts {
        let start = part * chunk_size + 1;
        let end = start.saturating_add(chunk_size - 1).min(page_count);
        let path = directory.path().join(format!("part-{:03}.pdf", part + 1));
        write_page_range(
            document.clone(),
            root,
            page_count,
            start..=end,
            input,
            &path,
        )?;
        output_bytes += fs::metadata(&path)
            .map_err(|source| SplitError::Output { path, source })?
            .len();
        if output_bytes > MAX_OUTPUT_BYTES {
            return Err(SplitError::OutputLimit);
        }
    }

    Ok(SplitOutput {
        directory: directory.keep(),
        parts,
    })
}
