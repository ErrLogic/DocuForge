# DocuForge

DocuForge is an offline-first desktop toolkit for PDF, image, and document
processing. The desktop app and command-line tools support local PDF
merging, splitting, page-range extraction, and lossless compression. The desktop app defaults to dark mode and offers a
light theme.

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

### Extract a PDF page range

In the desktop app, open **Extract PDF**, choose a source PDF, enter the first
and last pages, and select **Extract and save**. Page numbers start at 1, and
both endpoints are included.

From the command line, run the following command with an existing input PDF and a new output path.

```sh
cargo run --locked -p docuforge-pdf --bin docuforge-extract -- input.pdf selected.pdf 2 4
```

Open `selected.pdf` and check that it contains source pages 2 through 4 in
order. Page numbers start at 1, and the endpoints are inclusive. The command
preserves existing destinations. Run `cargo test --locked -p docuforge-pdf` to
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

### GitHub Actions binaries

For a successful CI run, download the artifact matching your OS and CPU
architecture from the run's **Artifacts** section. It contains the desktop app
and the merge, extract, split, and compress CLI tools. On Windows, the
executables have the `.exe` extension. On macOS and Linux, restore executable
permissions after extraction:

```sh
chmod +x docuforge docuforge-merge docuforge-extract docuforge-split docuforge-compress
```

The desktop app requires the system WebView runtime.
