#[cfg(windows)]
use std::env;
use std::io;
use std::io::Write;
use std::process::ExitCode;
#[cfg(windows)]
use teamy_git::windows_startup::detach_standalone_console;

fn main() -> eyre::Result<ExitCode> {
    #[cfg(windows)]
    if env::args_os().nth(1).is_none() {
        let _ = detach_standalone_console();
    }
    match teamy_git::main() {
        Ok(()) => Ok(ExitCode::SUCCESS),
        Err(error) if error.is::<teamy_git::HubFailure>() => {
            writeln!(io::stderr().lock(), "{error}")?;
            Ok(ExitCode::FAILURE)
        }
        Err(error) => Err(error),
    }
}
