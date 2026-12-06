#![recursion_limit = "512"]

pub mod actions;
mod app;
pub mod config;
mod console;
pub mod events;
pub mod http;
pub mod listeners;
pub mod models;
pub mod routes;
#[path = "../database/seeders/mod.rs"]
pub mod seeders;
pub mod services;
pub mod support;
pub mod testing;

pub use app::{configure, create};
pub mod jobs;
pub mod mail;
