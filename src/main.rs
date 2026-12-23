mod cli;
mod files;
mod gjf;
mod io;
mod lexer;
mod parser;
mod pipeline;
mod steps;

use cli::{Outcome, Response};

fn main() {
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let response = files::plan(&args).map_or_else(
        |usage| Response::from(Outcome::from(usage)),
        |plan| {
            std::thread::Builder::new()
                .stack_size(files::STACK)
                .spawn(move || {
                    files::run(
                        plan,
                        || io::read().map_err(|io::Failure(e)| e),
                        files::run_files,
                    )
                })
                .map_err(|e| e.to_string())
                .and_then(|worker| worker.join().map_err(|_| "panicked".to_owned()))
                .unwrap_or_else(|e| {
                    Response::from(Outcome::Internal(format!("jeer: internal error: {e}\n")))
                })
        },
    );
    let code = match io::write(&io::Writes {
        stdout: &response.stdout,
        stderr: &response.stderr,
    }) {
        io::Written::Done => response.code,
        io::Written::StdoutFailed | io::Written::StderrFailed => {
            Response::from(Outcome::Internal(String::new())).code
        }
    };
    std::process::exit(code);
}
