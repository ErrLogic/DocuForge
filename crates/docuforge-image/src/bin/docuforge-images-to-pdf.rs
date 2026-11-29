use std::{
    env,
    path::{Path, PathBuf},
    process::ExitCode,
};

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [output, first, rest @ ..] = args.as_slice() else {
        eprintln!("Usage: docuforge-images-to-pdf OUTPUT.pdf INPUT [INPUT ...]");
        return ExitCode::FAILURE;
    };
    let inputs: Vec<_> = std::iter::once(first)
        .chain(rest)
        .map(PathBuf::from)
        .collect();
    match docuforge_image::images_to_pdf(&inputs, Path::new(output)) {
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
