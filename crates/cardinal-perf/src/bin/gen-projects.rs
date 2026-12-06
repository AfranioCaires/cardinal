//! Writes the large test projects of the performance QA: `gen-projects [directory]`.

use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let Some(dir) = std::env::args_os().nth(1).map(PathBuf::from) else {
        eprintln!("usage: gen-projects <directory>");
        return ExitCode::from(2);
    };
    match cardinal_perf::generate::write_all(&dir) {
        Ok(paths) => {
            for path in paths {
                println!("{}", path.display());
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("gen-projects: {error}");
            ExitCode::FAILURE
        }
    }
}
