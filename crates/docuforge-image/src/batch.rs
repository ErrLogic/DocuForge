use std::{
    fs, io,
    path::{Path, PathBuf},
};

use crate::{Conversion, Dimensions, ImageError, convert};

const MAX_ITEMS: usize = 64;
const MAX_OUTPUT: u64 = 512 * 1024 * 1024;

/// A batch-level failure before its results can be published.
#[derive(Debug, thiserror::Error)]
pub enum BatchError {
    /// The selection is empty or exceeds the number of supported sources.
    #[error("select between 1 and {MAX_ITEMS} images")]
    Count,
    /// The converted images exceed the total output budget.
    #[error("converted images exceed the combined output limit of 512 MiB")]
    OutputLimit,
    /// The destination folder could not be accessed.
    #[error("cannot access batch output: {0}")]
    Output(#[from] io::Error),
}

/// The result of converting a single input in a batch.
#[derive(Debug)]
pub struct BatchItem {
    /// Original image path.
    pub input: PathBuf,
    /// The filename and dimensions on success, or the reason conversion failed.
    pub result: Result<(String, Dimensions), ImageError>,
}

/// Results in the order in which the images were supplied.
#[derive(Debug)]
pub struct BatchOutput {
    /// The new subfolder, or none when every image failed.
    pub directory: Option<PathBuf>,
    /// A result for each source image.
    pub items: Vec<BatchItem>,
}

/// Convert a bounded batch into a new directory inside an existing folder.
///
/// A malformed image does not prevent independent inputs from being converted.
/// Numbered output filenames prevent collisions and preserve the input order.
pub fn convert_batch(
    inputs: &[PathBuf],
    destination: &Path,
    settings: Conversion,
) -> Result<BatchOutput, BatchError> {
    if !(1..=MAX_ITEMS).contains(&inputs.len()) {
        return Err(BatchError::Count);
    }
    let directory = tempfile::Builder::new()
        .prefix("docuforge-images-")
        .tempdir_in(destination)?;
    let mut items = Vec::with_capacity(inputs.len());
    let mut bytes = 0;
    let mut has_output = false;
    for (index, input) in inputs.iter().enumerate() {
        let filename = format!("image-{:03}.{}", index + 1, settings.format.extension());
        let output = directory.path().join(&filename);
        let result = convert(input, &output, settings);
        if result.is_ok() {
            has_output = true;
            bytes += fs::metadata(&output)?.len();
            if bytes > MAX_OUTPUT {
                return Err(BatchError::OutputLimit);
            }
        }
        items.push(BatchItem {
            input: input.clone(),
            result: result.map(|dimensions| (filename, dimensions)),
        });
    }

    Ok(BatchOutput {
        directory: has_output.then(|| directory.keep()),
        items,
    })
}
