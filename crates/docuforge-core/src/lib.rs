//! Application use cases for DocuForge.

use std::{ops::RangeInclusive, path::PathBuf};

pub use docuforge_jobs::{JobEvent, JobQueue, QueueError};
use docuforge_pdf::{ExtractError, MergeError};
pub use docuforge_pdf::{PageImageFormat, PagePreview, PageSelection};

/// Status events for an accepted processing job.
pub type JobEvents<T> = tokio::sync::mpsc::Receiver<JobEvent<T>>;

/// The result produced by the PDF merge worker.
pub type MergeResult = Result<usize, MergeError>;

/// A failure while validating or submitting a merge request.
#[derive(Debug, thiserror::Error)]
pub enum StartMergeError {
    /// The request contains fewer than two sources.
    #[error(transparent)]
    Invalid(#[from] MergeError),
    /// The worker did not accept the job.
    #[error(transparent)]
    Queue(#[from] QueueError),
}

/// Validate a merge request and submit it for background processing.
///
/// Sources are merged in the order supplied. File validation and output
/// publication run on the blocking worker.
pub fn start_pdf_merge(
    queue: &JobQueue,
    inputs: Vec<PathBuf>,
    output: PathBuf,
) -> Result<JobEvents<MergeResult>, StartMergeError> {
    if inputs.len() < 2 {
        return Err(MergeError::TooFewInputs.into());
    }
    Ok(queue.submit(move || docuforge_pdf::merge(&inputs, &output))?)
}

/// Submit an inclusive, one-based page range for background extraction.
pub fn start_pdf_extract(
    queue: &JobQueue,
    input: PathBuf,
    selection: RangeInclusive<u32>,
    output: PathBuf,
) -> Result<JobEvents<Result<usize, ExtractError>>, QueueError> {
    queue.submit(move || docuforge_pdf::extract_pages(&input, selection, &output))
}

/// Submit a split into consecutive groups in a new output directory.
pub fn start_pdf_split(
    queue: &JobQueue,
    input: PathBuf,
    pages_per_file: std::num::NonZeroU32,
    destination: PathBuf,
) -> Result<JobEvents<Result<docuforge_pdf::SplitOutput, docuforge_pdf::SplitError>>, QueueError> {
    queue.submit(move || docuforge_pdf::split_pdf(&input, pages_per_file, &destination))
}

/// Submit lossless PDF compression to the background worker.
pub fn start_pdf_compress(
    queue: &JobQueue,
    input: PathBuf,
    output: PathBuf,
) -> Result<
    JobEvents<Result<docuforge_pdf::CompressionOutput, docuforge_pdf::CompressionError>>,
    QueueError,
> {
    queue.submit(move || docuforge_pdf::compress_pdf(&input, &output))
}

/// Submit extraction of distinct, one-based pages in source order.
pub fn start_pdf_selection(
    queue: &JobQueue,
    input: PathBuf,
    selection: PageSelection,
    output: PathBuf,
) -> Result<JobEvents<Result<usize, ExtractError>>, QueueError> {
    queue.submit(move || docuforge_pdf::extract_selection(&input, &selection, &output))
}

/// Submit rasterization of one PDF page to the background worker.
pub fn start_pdf_preview(
    queue: &JobQueue,
    input: PathBuf,
    page: u32,
) -> Result<JobEvents<Result<docuforge_pdf::PagePreview, docuforge_pdf::RenderError>>, QueueError> {
    queue.submit(move || docuforge_pdf::render_page(&input, page))
}

/// Save a previously rendered page to a new PNG on the background worker.
pub fn start_preview_export(
    queue: &JobQueue,
    preview: std::sync::Arc<PagePreview>,
    output: PathBuf,
) -> Result<JobEvents<Result<(), docuforge_pdf::RenderError>>, QueueError> {
    queue.submit(move || preview.save_png(&output))
}

pub use docuforge_image::{Conversion as ImageConversion, Format as ImageFormat, INPUT_EXTENSIONS};

/// Convert one image on the shared background worker.
pub fn start_image_conversion(
    queue: &JobQueue,
    input: PathBuf,
    output: PathBuf,
    settings: ImageConversion,
) -> Result<JobEvents<Result<docuforge_image::Dimensions, docuforge_image::ImageError>>, QueueError>
{
    queue.submit(move || docuforge_image::convert(&input, &output, settings))
}

/// Convert selected images sequentially on the shared background worker.
pub fn start_image_batch(
    queue: &JobQueue,
    inputs: Vec<PathBuf>,
    destination: PathBuf,
    settings: ImageConversion,
) -> Result<JobEvents<Result<docuforge_image::BatchOutput, docuforge_image::BatchError>>, QueueError>
{
    queue.submit(move || docuforge_image::convert_batch(&inputs, &destination, settings))
}

pub use docuforge_image::Metadata as ImageMetadata;

/// Inspect the metadata of one image on the background worker.
pub fn start_image_inspection(
    queue: &JobQueue,
    input: PathBuf,
) -> Result<JobEvents<Result<ImageMetadata, docuforge_image::ImageError>>, QueueError> {
    queue.submit(move || docuforge_image::inspect(&input))
}

/// Create a PDF from the provided image paths on the shared worker.
pub fn start_images_to_pdf(
    queue: &JobQueue,
    inputs: Vec<PathBuf>,
    output: PathBuf,
) -> Result<JobEvents<Result<usize, docuforge_image::ImageError>>, QueueError> {
    queue.submit(move || docuforge_image::images_to_pdf(&inputs, &output))
}

/// Convert a UTF-8 text document to PDF on the background worker.
pub fn start_text_to_pdf(
    queue: &JobQueue,
    input: PathBuf,
    output: PathBuf,
) -> Result<JobEvents<Result<usize, docuforge_document::DocumentError>>, QueueError> {
    queue.submit(move || docuforge_document::text_to_pdf(&input, &output))
}

/// Convert a supported document to PDF on the shared background worker.
pub fn start_document_conversion(
    queue: &JobQueue,
    input: PathBuf,
    output: PathBuf,
) -> Result<JobEvents<Result<usize, docuforge_document::DocumentError>>, QueueError> {
    queue.submit(move || docuforge_document::convert_document(&input, &output))
}

pub use docuforge_pdf::CompressionOutput;

/// Rasterize and compress PDF pages using the requested JPEG quality.
pub fn start_pdf_lossy_compress(
    queue: &JobQueue,
    input: PathBuf,
    output: PathBuf,
    quality: u8,
) -> Result<JobEvents<Result<CompressionOutput, docuforge_pdf::RenderError>>, QueueError> {
    queue.submit(move || docuforge_pdf::compress_rasterized(&input, &output, quality))
}

/// Export all pages of a PDF as numbered PNGs on the background worker.
pub fn start_pdf_png_batch(
    queue: &JobQueue,
    input: PathBuf,
    destination: PathBuf,
) -> Result<JobEvents<Result<docuforge_pdf::PageImages, docuforge_pdf::RenderError>>, QueueError> {
    queue.submit(move || docuforge_pdf::export_all_pages_png(&input, &destination))
}

/// Write the displayed page in PNG or JPEG on the shared background worker.
pub fn start_preview_image_export(
    queue: &JobQueue,
    preview: std::sync::Arc<PagePreview>,
    page: u32,
    output: PathBuf,
    format: PageImageFormat,
) -> Result<JobEvents<Result<(), docuforge_pdf::RenderError>>, QueueError> {
    queue.submit(move || preview.save_image(page, &output, format))
}

/// Export every page in the requested image format on the background worker.
pub fn start_pdf_image_batch(
    queue: &JobQueue,
    input: PathBuf,
    destination: PathBuf,
    format: PageImageFormat,
) -> Result<JobEvents<Result<docuforge_pdf::PageImages, docuforge_pdf::RenderError>>, QueueError> {
    queue.submit(move || docuforge_pdf::export_all_page_images(&input, &destination, format))
}
