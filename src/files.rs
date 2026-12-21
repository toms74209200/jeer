mod args;
mod disk;
mod verdict;

use std::path::PathBuf;

use crate::cli::Outcome;
use crate::pipeline::Profile;

pub use args::plan;
pub use disk::run;

#[derive(Debug, PartialEq, Eq)]
pub enum Request {
    Stdin,
    Files(Plan),
}

#[derive(Debug, PartialEq, Eq)]
pub struct Plan {
    profile: Profile,
    paths: Vec<PathBuf>,
}

pub struct Usage(String);

impl From<Usage> for Outcome {
    fn from(usage: Usage) -> Self {
        Outcome::Usage(usage.0)
    }
}
