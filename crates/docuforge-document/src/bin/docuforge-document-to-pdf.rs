use std::{env, path::Path, process::ExitCode};

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [input, output] = args.as_slice() else {
        eprintln!("Usage: docuforge-document-to-pdf INPUT.(txt|md|doc|docx|odt) OUTPUT.pdf");
        return ExitCode::FAILURE;
    };
    match docuforge_document::convert_document(Path::new(input), Path::new(output)) {
        Ok(pages) => {
            println!("Saved {pages} pages.");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
