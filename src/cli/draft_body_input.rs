use eyre::Context;
use eyre::bail;
use std::fs;
use std::io;
use std::io::Read;

pub(super) struct DraftBodyInput;

impl DraftBodyInput {
    pub(super) fn read(body_file: Option<&str>, body_stdin: bool) -> eyre::Result<String> {
        match (body_file, body_stdin) {
            (Some(path), false) => {
                fs::read_to_string(path).wrap_err("cannot read UTF-8 draft body from --body-file")
            }
            (None, true) => {
                let mut body = String::new();
                io::stdin()
                    .lock()
                    .read_to_string(&mut body)
                    .wrap_err("cannot read UTF-8 draft body from stdin")?;
                Ok(body)
            }
            _ => {
                bail!("provide exactly one of --body-file or --body-stdin");
            }
        }
    }
}
