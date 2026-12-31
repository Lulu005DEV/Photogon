//! Trained models that run on this computer: finding the subject, finding
//! the object under a point or in a box, and filling holes. Each model is a
//! file its makers publish; nothing here is part of the installer, and no
//! picture ever leaves the computer.

mod boxed;
pub mod catalog;
pub mod click;
pub mod fetch;
pub mod fill;
pub mod kit;
pub mod picture;
pub mod sky;
pub mod store;
pub mod subject;
mod whole;

mod graph;
mod lama;
mod lama_waves;
mod runner;
mod sample;

pub use catalog::Model;
pub use kit::Kit;
pub use picture::{Map, Picture};
pub use store::Store;

/// Why a model could not be used.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the model has not been downloaded")]
    Missing,
    #[error("the file of the model is damaged")]
    Damaged,
    #[error("the model could not run: {0}")]
    Run(String),
    #[error("{0}")]
    File(#[from] std::io::Error),
}

impl Error {
    /// Any error of the runner, in its own words.
    fn run(e: impl std::fmt::Display) -> Self {
        Self::Run(format!("{e:#}"))
    }
}

pub type Result<T> = std::result::Result<T, Error>;
