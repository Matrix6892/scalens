//! Чистая часть анализатора: текст на входе, значения на выходе.
//! Файлы читает и процессы запускает только `main.rs`.

pub mod args;
pub mod diff;
mod effects;
pub mod items;
pub mod json;
pub mod lexer;
pub mod lints;
pub mod map;
#[cfg(test)]
mod regressions;
pub mod report;
pub mod rules;
pub mod scope;
