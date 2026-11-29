use std::{
    io::{self, Seek, Write},
    path::{Path, PathBuf},
};

use lopdf::Object;

use crate::{MAX_TOTAL_INPUT_BYTES, parse_source, read_source, write_new};

/// The sizes of the source and the file saved by lossless compression.
#[derive(Debug)]
pub struct CompressionOutput {
    /// Size of the original PDF, in bytes.
    pub original_bytes: u64,
    /// Size of the saved PDF, in bytes.
    pub output_bytes: u64,
}

/// A failure while performing lossless PDF compression.
#[derive(Debug, thiserror::Error)]
pub enum CompressionError {
    /// The source is unreadable or uses unsupported PDF features.
    #[error("invalid or unsupported PDF {path:?}: {reason}")]
    Input {
        /// The source file.
        path: PathBuf,
        /// The reason the operation failed.
        reason: String,
    },
    /// The destination could not be written or already exists.
    #[error("cannot write {path:?}: {source}")]
    Output {
        /// The requested destination.
        path: PathBuf,
        /// The underlying filesystem error.
        source: io::Error,
    },
}

/// Compress unfiltered PDF streams without reducing image or page quality.
///
/// Writes a new file without replacing an existing destination. If compression
/// yields no size saving, writes the original bytes instead.
pub fn compress_pdf(input: &Path, output: &Path) -> Result<CompressionOutput, CompressionError> {
    let invalid = |reason| CompressionError::Input {
        path: input.to_path_buf(),
        reason,
    };
    let mut remaining = MAX_TOTAL_INPUT_BYTES;
    let bytes = read_source(input, &mut remaining).map_err(invalid)?;
    let mut document = parse_source(&bytes).map_err(invalid)?;
    if document.page_iter().next().is_none() || document.xref_recovery.is_some() {
        return Err(invalid(
            "the document has an invalid page tree or cross-reference table".into(),
        ));
    }
    if document
        .objects
        .values()
        .any(|object| object.as_dict().is_ok_and(|dict| dict.has(b"ByteRange")))
    {
        return Err(invalid("digitally signed PDFs are unsupported".into()));
    }

    for object in document.objects.values_mut() {
        if let Object::Stream(stream) = object
            && stream.allows_compression
            && !stream.dict.has(b"F")
        {
            stream
                .compress()
                .map_err(|error| invalid(error.to_string()))?;
        }
    }

    save_smaller(&mut document, &bytes, output).map_err(|source| CompressionError::Output {
        path: output.to_path_buf(),
        source,
    })
}

pub(super) fn save_smaller(
    document: &mut lopdf::Document,
    bytes: &[u8],
    output: &Path,
) -> io::Result<CompressionOutput> {
    let original_bytes = bytes.len() as u64;
    let output_bytes = write_new(output, |file| {
        document.save_to(file)?;
        let candidate_size = file.stream_position()?;
        if candidate_size >= original_bytes {
            file.rewind()?;
            file.write_all(bytes)?;
            file.set_len(original_bytes)?;
            return Ok(original_bytes);
        }
        Ok(candidate_size)
    })?;
    Ok(CompressionOutput {
        original_bytes,
        output_bytes,
    })
}
