use std::io::{Read, Write};

pub struct Writes<'a> {
    pub stdout: &'a str,
    pub stderr: &'a str,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Failure(pub String);

pub fn read() -> Result<Vec<u8>, Failure> {
    let mut stdin = Vec::new();
    std::io::stdin()
        .read_to_end(&mut stdin)
        .map(|_| stdin)
        .map_err(|e| Failure(format!("cannot read stdin: {e}")))
}

#[derive(Debug, PartialEq, Eq)]
pub enum Written {
    Done,
    StdoutFailed,
    StderrFailed,
}

pub fn write(writes: &Writes) -> Written {
    let stdout = std::io::stdout()
        .write_all(writes.stdout.as_bytes())
        .and_then(|()| std::io::stdout().flush());
    let stderr = stdout.as_ref().map_or_else(
        |e| format!("{}jeer: cannot write stdout: {e}\n", writes.stderr),
        |()| writes.stderr.to_owned(),
    );
    match (stdout, std::io::stderr().write_all(stderr.as_bytes())) {
        (_, Err(_)) => Written::StderrFailed,
        (Err(_), Ok(())) => Written::StdoutFailed,
        (Ok(()), Ok(())) => Written::Done,
    }
}
