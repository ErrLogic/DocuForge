use std::{env, num::NonZeroU32, path::Path, process::ExitCode};

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [input, destination, size] = args.as_slice() else {
        eprintln!("Usage: docuforge-split INPUT.pdf OUTPUT_DIRECTORY PAGES_PER_FILE");
        return ExitCode::FAILURE;
    };
    let Some(size) = size
        .to_str()
        .and_then(|value| value.parse::<NonZeroU32>().ok())
    else {
        eprintln!("Pages per file must be a positive integer.");
        return ExitCode::FAILURE;
    };
    match docuforge_pdf::split_pdf(Path::new(input), size, Path::new(destination)) {
        Ok(output) => {
            println!(
                "Wrote {} PDF files to {}.",
                output.parts,
                output.directory.display()
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
