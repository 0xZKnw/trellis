use std::{env, fs, process::ExitCode};

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    let mut log = None;
    let mut suites = None;
    let mut minimum = None;
    while let Some(arg) = args.next() {
        let mut number = || args.next()?.to_str()?.parse::<u64>().ok();
        match arg.to_str() {
            Some("--suites") => suites = number(),
            Some("--min-passed") => minimum = number(),
            Some("-h" | "--help") => {
                println!("check-test-counts LOG --suites N --min-passed N");
                return ExitCode::SUCCESS;
            }
            _ if log.is_none() && !arg.to_string_lossy().starts_with('-') => log = Some(arg),
            _ => return ExitCode::from(2),
        }
    }
    let (Some(path), Some(suites @ 1..), Some(minimum)) = (log, suites, minimum) else {
        eprintln!("usage: check-test-counts LOG --suites N --min-passed N");
        return ExitCode::from(2);
    };
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(e) => {
            eprintln!("{path:?}: {e}");
            return ExitCode::FAILURE;
        }
    };
    match mlxl3_checks::check_counts(&String::from_utf8_lossy(&bytes), suites, minimum) {
        Ok(t) => {
            println!(
                "{} suites, {} passed, {} ignored",
                t.suites, t.passed, t.ignored
            );
            ExitCode::SUCCESS
        }
        Err(errors) => {
            for error in errors {
                eprintln!("error: {error}");
            }
            ExitCode::FAILURE
        }
    }
}
