mod cli;
mod files;
mod gjf;
mod io;
mod lexer;
mod parser;
mod pipeline;
mod steps;

use cli::{Outcome, Response};

type Job = Box<dyn FnOnce() -> Outcome + Send>;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let job: Result<Job, Outcome> = match files::plan(&args) {
        Ok(files::Request::Files(plan)) => Ok(Box::new(move || files::run(plan))),
        Ok(files::Request::Stdin) => cli::plan(&args).map_err(Outcome::from).and_then(|plan| {
            io::read()
                .map(|stdin| -> Job { Box::new(move || cli::run(plan, &stdin)) })
                .map_err(|io::Failure(e)| Outcome::Internal(format!("jeer: {e}\n")))
        }),
        Err(usage) => Err(Outcome::from(usage)),
    };
    let outcome = job.map_or_else(std::convert::identity, |job| {
        std::thread::Builder::new()
            .stack_size(1 << 30)
            .spawn(job)
            .map_err(|e| e.to_string())
            .and_then(|worker| worker.join().map_err(|_| "panicked".to_owned()))
            .unwrap_or_else(|e| Outcome::Internal(format!("jeer: internal error: {e}\n")))
    });
    let response = Response::from(outcome);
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
