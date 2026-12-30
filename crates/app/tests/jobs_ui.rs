//! Ten everyday jobs, each after a published Photoshop tutorial, step by step
//! with Photogon's own commands, dialogs and tools. With `PHOTOGON_JOBS`
//! naming a folder with photos (see `kit::photo`) the results are written to
//! `made` in it.

#![allow(clippy::unwrap_used)]

mod common;

#[path = "jobs/cut_out.rs"]
mod cut_out;
#[path = "jobs/kit.rs"]
mod kit;
#[path = "jobs/paint.rs"]
mod paint;
#[path = "jobs/photos.rs"]
mod photos;
#[path = "jobs/print.rs"]
mod print;
#[path = "jobs/web.rs"]
mod web;
