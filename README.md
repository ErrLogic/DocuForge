# DocuForge

DocuForge is an offline-first desktop toolkit for PDF, image, and document
processing. It supports PDF merging, splitting, selected-page extraction,
and lossless or lossy compression. With PDFium installed, the desktop app can preview
PDF pages and the CLI can export pages to PNG or JPEG. The desktop app
defaults to dark mode and offers a light theme.

## Development

Install Rust through rustup. The workspace uses stable Rust, rustfmt, and Clippy.

- On Windows, install the Microsoft C++ Build Tools with the Desktop development
  with C++ workload and the WebView2 Runtime.
- macOS uses the system WebKit runtime and requires the Xcode Command Line Tools for building.
- On Debian and Ubuntu, install the native desktop build dependencies:

  ```sh
  sudo apt-get install libgtk-3-dev libwebkit2gtk-4.1-dev libayatana-appindicator3-dev libxdo-dev
  ```

On Linux, the file dialogs use the desktop XDG portal. Install the portal backend for your desktop session. RFD can fall back to Zenity when the portal is unavailable.

See the [Dioxus platform setup guide](https://dioxuslabs.com/learn/0.7/getting_started/) for other Linux distributions.

Run the desktop app from the repository root:

```sh
cargo run --locked -p docuforge
```

Validate the workspace:

```sh
cargo fmt --all -- --check
cargo check --locked --workspace
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo test --locked --workspace
```

## Test the desktop app and CLI

### Desktop launch and theme

Run `cargo run --locked -p docuforge` with the desktop dependencies installed.
Confirm that the DocuForge window opens in dark mode and that **Light theme**
switches between the two themes.

### PDF merge in the desktop app

1. Click **Add PDFs** and select at least two files.
2. Use **Up**, **Down**, or **Remove** to arrange the source list.
3. Click **Merge and save** and choose a new destination. The status reports
   when processing starts and where the result was saved.
4. Open the resulting PDF and check that its page order matches the list.
   Try the same destination again to check that the app reports the conflict
   and preserves the first output.

To verify the background job and its generated PDF without opening a desktop
window, run:

```sh
cargo test --locked -p docuforge-core -p docuforge-jobs
```

### Standalone PDF merge command

Build and test the standalone merge command with Rust and Cargo. It does not
require a desktop WebView, PDFium, or LibreOffice.

```sh
cargo test --locked -p docuforge-pdf
cargo build --locked -p docuforge-pdf --bin docuforge-merge
cargo run --locked -p docuforge-pdf --bin docuforge-merge -- merged.pdf "first.pdf" "second.pdf"
```

Use two existing PDFs and a new output path. Open the result in a PDF viewer
and check that all pages from the first input appear before those from the
second. Repeating the command with the same output path should fail and leave
the first result intact. PDF merge accepts up to 128 MiB of input in total.
Encrypted PDFs and interactive forms are rejected. The result carries page
content and resources, while document-level metadata and bookmarks are omitted.

### Extract selected PDF pages

In the desktop app, open **Extract PDF**, choose a source PDF, and enter pages
such as `1,3-5,8` or a single range such as `2-4`. Select **Extract and save**.
Page numbers start at 1. Range endpoints are inclusive, duplicates are combined,
and output pages follow their source order.

From the command line, run the following command with an existing input PDF and a new output path.

```sh
cargo run --locked -p docuforge-pdf --bin docuforge-extract -- input.pdf selected.pdf "1,3-5,8"
# A single range can also be passed as two numbers:
cargo run --locked -p docuforge-pdf --bin docuforge-extract -- input.pdf selected-range.pdf 2 4
```

Open the extracted PDF to check its page order. The command preserves existing
destinations. Run `cargo test --locked -p docuforge-pdf` to
verify the operation without desktop dependencies.

### Split a PDF into separate files

In the desktop app, open **Split PDF**, choose a source PDF, enter the number
of pages per file, and select **Split and save**. Choose an existing folder.
DocuForge creates a new subfolder containing `part-001.pdf`, `part-002.pdf`,
and so on. The last part can contain fewer pages.

The equivalent CLI command splits a PDF into groups of two pages.

```sh
cargo run --locked -p docuforge-pdf --bin docuforge-split -- input.pdf output-folder 2
```

Open each part in order and check that together they contain every source page.
Each split accepts up to 256 parts and 512 MiB of combined output.

### Compress a PDF without quality loss

In the desktop app, open **Compress PDF**, select a source file, and choose
**Compress and save**. The result shows the original and saved sizes.
DocuForge saves an unchanged copy if the optimized file would be as large or
larger. Encrypted PDFs, digitally signed PDFs, and interactive forms are
unsupported.

```sh
cargo run --locked -p docuforge-pdf --bin docuforge-compress -- input.pdf optimized.pdf
```

For lossy compression, enable **Use lossy compression** and set JPEG quality
from 1 to 100. This mode requires PDFium and supports documents of up to
96 pages. A reduced result contains rasterized pages. Selectable text, links,
annotations as interactive objects, and metadata are discarded. If the
conversion does not save space, DocuForge writes the original bytes.

```sh
cargo run --locked -p docuforge-pdf --bin docuforge-compress -- input.pdf smaller.pdf --lossy 70
```

### Preview a PDF or export an image

**Preview PDF** opens one page at a time with **Previous** and **Next** controls.
Use **Select page** to add up to 128 pages to the thumbnail tray, then select
**Save selected as PDF** to extract them in source order.
Choose PNG or JPEG as the export format, then save the displayed page or
all pages to a new numbered subfolder. JPEG uses quality 85. Both use the same renderer and fit the
page within 1000 × 1300 pixels while preserving its aspect ratio.

1. Obtain the PDFium Chromium 8125 library for your OS and CPU. Use the non-V8
   archive. [PDFium binary release](https://github.com/bblanchon/pdfium-binaries/releases/tag/chromium%2F8125)
2. Extract the shared library. Set `DOCUFORGE_PDFIUM` to its absolute path
   before starting DocuForge, or place it beside the executable. The library
   is named `pdfium.dll` on Windows, `libpdfium.dylib` on macOS, and
   `libpdfium.so` on Linux.

```sh
export DOCUFORGE_PDFIUM=/absolute/path/to/libpdfium.so
cargo run --locked -p docuforge-pdf --bin docuforge-render -- input.pdf page.png 2
cargo run --locked -p docuforge-pdf --bin docuforge-render -- input.pdf output-folder --all
cargo run --locked -p docuforge-pdf --bin docuforge-render -- input.pdf page.jpg 2 --jpeg
cargo test --locked -p docuforge-pdf --test pdf_operations rasterizes_the_requested_page -- --ignored
```

In Windows PowerShell, use
`$env:DOCUFORGE_PDFIUM = 'C:\absolute\path\to\pdfium.dll'`.

### Convert or resize images

Open **Convert Image**, choose an image, and select PNG, JPEG, WebP, BMP, or GIF.
**Resize to fit** keeps the aspect ratio within the requested dimensions.
JPEG quality ranges from 1 to 100. JPEG and BMP composite transparent pixels on white. PNG and lossless WebP
retain transparency. GIF uses a limited color palette. Animated files use
the first or default frame. The converter applies EXIF orientation and omits
metadata and color profiles.

```sh
cargo run --locked -p docuforge-image --bin docuforge-image-convert -- photo.png converted.jpg jpg 1600 1200 85
```

Select multiple images to convert them together with the same settings. The
app saves successful conversions in a new subfolder and reports the result of
each input. The batch CLI uses original dimensions and JPEG quality 85.

```sh
cargo run --locked -p docuforge-image --bin docuforge-image-batch -- output-folder png first.jpg second.jpg
```

To inspect a single image, select **Inspect metadata**. DocuForge shows its
detected format, dimensions before orientation, file size, alpha channel,
EXIF orientation, and whether EXIF data or an ICC profile is present.

```sh
cargo run --locked -p docuforge-image --bin docuforge-image-info -- photo.jpg
```

### Combine images into a PDF

In **Convert Image**, select images in a supported format, arrange the list, and choose
**Save images as PDF**. The result contains one image per A4 page, in the
displayed order, with transparency composited onto white.

```sh
cargo run --locked -p docuforge-image --bin docuforge-images-to-pdf -- album.pdf first.png second.jpg
```

### Convert plain text or Markdown to PDF

Open **Document to PDF**, choose a UTF-8 TXT or Markdown file, and select **Convert and save**.
DocuForge wraps long lines and creates searchable text using the embedded
DejaVu Sans Mono font. Unsupported glyphs produce an error. Complex scripts
that require shaping or bidirectional layout are outside the supported layout.
Markdown uses a text-oriented layout with headings, lists, paragraphs, and
code. Raw HTML is omitted and external resources are never fetched.

```sh
cargo run --locked -p docuforge-document --bin docuforge-document-to-pdf -- notes.txt notes.pdf
```

### Convert DOC, DOCX, or ODT with LibreOffice

Install LibreOffice Writer to enable conversion from **Document to PDF** or
the CLI. DocuForge uses a temporary LibreOffice profile with macros and
automatic Writer link updates disabled. Conversion has a 45-second timeout.
Office files with macros or encryption are unsupported. The Linux CI job
installs LibreOffice Writer for its integration test.

On Linux, DocuForge looks for `soffice` on `PATH`. On Windows and macOS, it
checks the standard installation location. To use another installation, set
`DOCUFORGE_LIBREOFFICE` to the absolute path of `soffice` (or `soffice.com` on
Windows).

```sh
cargo run --locked -p docuforge-document --bin docuforge-document-to-pdf -- notes.docx notes.pdf
```

### GitHub Actions binaries

For a successful CI run, download the artifact matching your OS and CPU
architecture from the run's **Artifacts** section. It contains the desktop app
and CLI tools for PDF, image, and document processing. On Windows, the
executables have the `.exe` extension. On macOS and Linux, restore executable
permissions after extraction:

```sh
chmod +x docuforge docuforge-merge docuforge-extract docuforge-split docuforge-compress docuforge-render docuforge-image-convert docuforge-image-batch docuforge-image-info docuforge-images-to-pdf docuforge-document-to-pdf
```

The desktop app requires the system WebView runtime. Preview and PDF image export
require the separately installed PDFium library.


### Build installers and publish a release

The **Desktop installers** workflow builds an x64 MSI for Windows, DMGs for
Intel and Apple silicon Macs, and an x64 DEB for supported Debian/Ubuntu
systems. Manual workflow runs generate installer artifacts. A matching
version tag, such as `v0.1.0` for workspace version `0.1.0`, also publishes
them to GitHub Releases after CI and package validation pass.

The workflow uses Dioxus CLI 0.7.10. Linux packaging requires the desktop
development libraries listed above. Windows requires the WebView2 Runtime,
and macOS uses the system WebKit framework. PDFium and LibreOffice Writer
are optional runtime dependencies installed separately. Signed and notarized
distribution requires signing credentials. The workflow does not configure them.
