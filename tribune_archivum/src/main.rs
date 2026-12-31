#![warn(clippy::cognitive_complexity)]
mod server;
mod verifier;

use std::{
    env, fs, io,
    panic::{self, UnwindSafe},
    path::{Path, PathBuf},
    process::ExitCode,
};

const USAGE: &str = "usage: <program> <book.epub | folder | serve>";
const EXIT_INVALID: u8 = 1;
const EXIT_UNUSABLE: u8 = 2;

fn main() -> ExitCode {
    let arguments: Vec<_> = env::args_os().skip(1).collect();
    let [target] = arguments.as_slice() else {
        eprintln!("{USAGE}");
        return ExitCode::from(EXIT_UNUSABLE);
    };
    let target = Path::new(target);
    if target.as_os_str() == "serve" {
        return server::run();
    }
    if target.is_dir() {
        check_folder(target)
    } else {
        check_book(target)
    }
}

fn check_book(path: &Path) -> ExitCode {
    match verify(path) {
        Ok(()) => {
            println!("OK");
            ExitCode::SUCCESS
        }
        Err(error) => {
            println!("ERROR: {error}");
            ExitCode::from(EXIT_INVALID)
        }
    }
}

fn check_folder(folder: &Path) -> ExitCode {
    let mut books = Vec::new();
    let mut unreadable = Vec::new();
    find_books(folder, &mut books, &mut unreadable);
    books.sort();

    let failures: Vec<(&PathBuf, String)> = books
        .iter()
        .filter_map(|book| verify(book).err().map(|error| (book, error)))
        .collect();

    report(books.len(), &failures, &unreadable);
    exit_code(books.len(), failures.len(), unreadable.len())
}

fn find_books(folder: &Path, books: &mut Vec<PathBuf>, unreadable: &mut Vec<String>) {
    if let Err(error) = scan(folder, books, unreadable) {
        unreadable.push(format!("{}: {error}", folder.display()));
    }
}

fn scan(folder: &Path, books: &mut Vec<PathBuf>, unreadable: &mut Vec<String>) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            find_books(&path, books, unreadable);
        } else if is_epub(&path) {
            books.push(path);
        }
    }
    Ok(())
}

fn is_epub(path: &Path) -> bool {
    path.is_file()
        && path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("epub"))
}

fn report(total: usize, failures: &[(&PathBuf, String)], unreadable: &[String]) {
    for (book, error) in failures {
        println!("{}\n    {error}", book.display());
    }
    for folder in unreadable {
        println!("could not read {folder}");
    }
    println!(
        "{total} checked, {} ok, {} failed",
        total - failures.len(),
        failures.len()
    );
}

fn exit_code(total: usize, failed: usize, unreadable: usize) -> ExitCode {
    if failed > 0 {
        ExitCode::from(EXIT_INVALID)
    } else if total == 0 || unreadable > 0 {
        ExitCode::from(EXIT_UNUSABLE)
    } else {
        ExitCode::SUCCESS
    }
}

fn verify(path: &Path) -> Result<(), String> {
    let name = path.to_str().ok_or("path is not valid UTF-8")?;
    let output = PathBuf::from(format!("{name}.tmp"));
    let output_existed = output.exists();

    let result = catch_panic(|| {
        verifier::verify_epub(name)
            .map(drop)
            .map_err(|error| error.to_string())
    });

    if !output_existed {
        remove_output(&output)?;
    }
    result
}

fn catch_panic(run: impl FnOnce() -> Result<(), String> + UnwindSafe) -> Result<(), String> {
    panic::catch_unwind(run).unwrap_or_else(|_| Err("verifier panicked".to_string()))
}

fn remove_output(output: &Path) -> Result<(), String> {
    match fs::remove_file(output) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            Err(format!("could not remove {}: {error}", output.display()))
        }
        _ => Ok(()),
    }
}