use std::{env, path::Path, process::ExitCode};

use docuforge_pdf::{PageSelection, extract_pages, extract_selection};

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let result = match args.as_slice() {
        [input, output, selection] => {
            let Some(selection) = selection.to_str() else {
                eprintln!("The page selection must be valid text.");
                return ExitCode::FAILURE;
            };
            let selection = match selection.parse::<PageSelection>() {
                Ok(selection) => selection,
                Err(error) => {
                    eprintln!("{error}");
                    return ExitCode::FAILURE;
                }
            };
            extract_selection(Path::new(input), &selection, Path::new(output))
        }
        [input, output, start, end] => {
            let page = |value: &std::ffi::OsStr| value.to_str()?.parse::<u32>().ok();
            let (Some(start), Some(end)) = (page(start), page(end)) else {
                eprintln!("Page numbers must be positive integers.");
                return ExitCode::FAILURE;
            };
            extract_pages(Path::new(input), start..=end, Path::new(output))
        }
        _ => {
            eprintln!("Usage: docuforge-extract INPUT.pdf OUTPUT.pdf PAGE_LIST");
            eprintln!("       docuforge-extract INPUT.pdf OUTPUT.pdf FIRST_PAGE LAST_PAGE");
            return ExitCode::FAILURE;
        }
    };
    match result {
        Ok(pages) => {
            println!("Wrote {pages} pages.");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
