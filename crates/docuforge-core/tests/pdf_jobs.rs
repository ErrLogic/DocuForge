use std::path::Path;

use docuforge_core::{JobEvent, JobQueue, StartMergeError, start_pdf_merge};
use lopdf::{Document, Object, dictionary};
use tokio::runtime::Builder;

fn write_pdf(path: &Path, width: i64) {
    let mut pdf = Document::with_version("1.7");
    let pages = pdf.new_object_id();
    let page = pdf.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages,
        "MediaBox" => vec![0.into(), 0.into(), width.into(), 200.into()],
        "Resources" => dictionary! {},
    });
    pdf.objects.insert(
        pages,
        Object::Dictionary(dictionary! {
            "Type" => "Pages", "Count" => 1, "Kids" => vec![Object::Reference(page)],
        }),
    );
    let catalog = pdf.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages });
    pdf.trailer.set("Root", catalog);
    pdf.save(path).unwrap();
}

#[test]
fn merges_through_the_background_job_and_reports_failure_on_retry() {
    let directory = tempfile::tempdir().unwrap();
    let first = directory.path().join("first.pdf");
    let second = directory.path().join("second.pdf");
    let output = directory.path().join("merged.pdf");
    write_pdf(&first, 200);
    write_pdf(&second, 300);

    let queue = JobQueue::default();
    assert!(matches!(
        start_pdf_merge(&queue, vec![first.clone()], output.clone()),
        Err(StartMergeError::Invalid(_))
    ));

    Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(async {
            let sources = vec![second, first];
            let mut events = start_pdf_merge(&queue, sources.clone(), output.clone()).unwrap();
            assert!(matches!(events.recv().await, Some(JobEvent::Processing)));
            assert!(matches!(
                events.recv().await,
                Some(JobEvent::Finished(Ok(Ok(2))))
            ));
            assert!(events.recv().await.is_none());

            let bytes = std::fs::read(&output).unwrap();
            let pdf = Document::load_mem(&bytes).unwrap();
            let widths: Vec<_> = pdf
                .page_iter()
                .map(|id| {
                    pdf.get_dictionary(id)
                        .unwrap()
                        .get(b"MediaBox")
                        .unwrap()
                        .as_array()
                        .unwrap()[2]
                        .as_i64()
                        .unwrap()
                })
                .collect();
            assert_eq!(widths, [300, 200]);

            let mut retry = start_pdf_merge(&queue, sources, output.clone()).unwrap();
            assert!(matches!(retry.recv().await, Some(JobEvent::Processing)));
            assert!(matches!(
                retry.recv().await,
                Some(JobEvent::Finished(Ok(Err(_))))
            ));
            assert_eq!(std::fs::read(output).unwrap(), bytes);
        });
}

#[test]
fn extracts_through_the_background_job_and_reports_invalid_ranges() {
    use docuforge_core::{start_pdf_extract, start_pdf_selection};

    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("source.pdf");
    let output = directory.path().join("extracted.pdf");
    write_pdf(&source, 350);

    Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(async {
            let queue = JobQueue::default();
            let mut invalid =
                start_pdf_extract(&queue, source.clone(), 1..=2, output.clone()).unwrap();
            assert!(matches!(invalid.recv().await, Some(JobEvent::Processing)));
            assert!(matches!(
                invalid.recv().await,
                Some(JobEvent::Finished(Ok(Err(_))))
            ));
            assert!(!output.exists());

            let selection = "1,1".parse().unwrap();
            let mut events =
                start_pdf_selection(&queue, source, selection, output.clone()).unwrap();
            assert!(matches!(events.recv().await, Some(JobEvent::Processing)));
            assert!(matches!(
                events.recv().await,
                Some(JobEvent::Finished(Ok(Ok(1))))
            ));
            assert_eq!(Document::load(output).unwrap().page_iter().count(), 1);
        });
}

#[test]
fn publishes_split_output_through_the_background_job() {
    use std::num::NonZeroU32;

    use docuforge_core::start_pdf_split;

    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("source.pdf");
    write_pdf(&source, 350);

    Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(async {
            let mut events = start_pdf_split(
                &JobQueue::default(),
                source,
                NonZeroU32::MIN,
                directory.path().to_path_buf(),
            )
            .unwrap();
            assert!(matches!(events.recv().await, Some(JobEvent::Processing)));
            let Some(JobEvent::Finished(Ok(Ok(output)))) = events.recv().await else {
                panic!("split did not return its output directory");
            };
            assert_eq!(output.parts, 1);
            let pdf = Document::load(output.directory.join("part-001.pdf")).unwrap();
            assert_eq!(pdf.page_iter().count(), 1);
        });
}

#[test]
fn reports_compression_sizes_through_the_background_job() {
    use docuforge_core::start_pdf_compress;

    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("source.pdf");
    let destination = directory.path().join("optimized.pdf");
    write_pdf(&source, 350);

    Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(async {
            let mut events =
                start_pdf_compress(&JobQueue::default(), source.clone(), destination.clone())
                    .unwrap();
            assert!(matches!(events.recv().await, Some(JobEvent::Processing)));
            let Some(JobEvent::Finished(Ok(Ok(output)))) = events.recv().await else {
                panic!("compression did not return its output sizes");
            };
            assert_eq!(
                output.original_bytes,
                std::fs::metadata(source).unwrap().len()
            );
            assert_eq!(
                output.output_bytes,
                std::fs::metadata(&destination).unwrap().len()
            );
            assert!(output.output_bytes <= output.original_bytes);
            assert_eq!(Document::load(destination).unwrap().page_iter().count(), 1);
        });
}

#[test]
fn exports_the_rendered_snapshot_without_overwriting() {
    use std::sync::Arc;

    use docuforge_core::{PagePreview, start_preview_export};

    let directory = tempfile::tempdir().unwrap();
    let output = directory.path().join("snapshot.png");
    let rendered = Arc::new(PagePreview {
        png: vec![137, 80, 78, 71, 13, 10, 26, 10],
        thumbnail_png: Vec::new(),
        total_pages: 1,
    });
    Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(async {
            let queue = JobQueue::default();
            let mut events =
                start_preview_export(&queue, Arc::clone(&rendered), output.clone()).unwrap();
            assert!(matches!(events.recv().await, Some(JobEvent::Processing)));
            assert!(matches!(
                events.recv().await,
                Some(JobEvent::Finished(Ok(Ok(()))))
            ));
            assert_eq!(std::fs::read(&output).unwrap(), rendered.png);

            let mut retry = start_preview_export(&queue, rendered, output.clone()).unwrap();
            assert!(matches!(retry.recv().await, Some(JobEvent::Processing)));
            assert!(matches!(
                retry.recv().await,
                Some(JobEvent::Finished(Ok(Err(_))))
            ));
        });
}
