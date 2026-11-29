use std::{env, path::Path, process::ExitCode};

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [input, output] = args.as_slice() else {
        eprintln!("Usage: docuforge-compress INPUT.pdf OUTPUT.pdf");
        return ExitCode::FAILURE;
    };
    match docuforge_pdf::compress_pdf(Path::new(input), Path::new(output)) {
        Ok(result) => {
            println!(
                "Original: {} bytes. Saved: {} bytes.",
                result.original_bytes, result.output_bytes
            );
            if result.output_bytes == result.original_bytes {
                println!("No size reduction; saved an unchanged copy.");
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
