use std::{env, path::Path, process::ExitCode};

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [input, output, page] = args.as_slice() else {
        eprintln!(
            "Usage: docuforge-render INPUT.pdf OUTPUT.png PAGE or INPUT.pdf OUTPUT_DIRECTORY --all"
        );
        return ExitCode::FAILURE;
    };
    if page == "--all" {
        return match docuforge_pdf::export_all_pages_png(Path::new(input), Path::new(output)) {
            Ok(result) => {
                println!(
                    "Saved {} images to {}.",
                    result.pages,
                    result.directory.display()
                );
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("{error}");
                ExitCode::FAILURE
            }
        };
    }
    let Some(page) = page.to_str().and_then(|value| value.parse::<u32>().ok()) else {
        eprintln!("The page number must be a positive integer.");
        return ExitCode::FAILURE;
    };
    match docuforge_pdf::export_page_png(Path::new(input), page, Path::new(output)) {
        Ok(()) => {
            println!("Saved page {page} as PNG.");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
