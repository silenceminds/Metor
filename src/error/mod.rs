// src/error/mod.rs
use colored::Colorize;

pub fn report_error(stage: &str, message: &str) -> String {
    format!(
        "[{}] {}\n{}",
        stage.red().bold(),
        "Error detected:".red(),
        message.yellow()
    )
}