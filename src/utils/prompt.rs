//! Interactive prompt utilities

use crate::utils::error::{DeploytixVmError, Result};
use dialoguer::{Confirm, FuzzySelect, Input};

/// Prompt the user for a text input
#[allow(dead_code)]
pub fn prompt_input(prompt: &str, default: Option<&str>) -> Result<String> {
    let mut builder = Input::<String>::new().with_prompt(prompt);
    if let Some(d) = default {
        builder = builder.default(d.to_string());
    }
    builder
        .interact_text()
        .map_err(|_| DeploytixVmError::UserCancelled)
}

/// Prompt the user for a yes/no confirmation
#[allow(dead_code)]
pub fn prompt_confirm(prompt: &str, default: bool) -> Result<bool> {
    Confirm::new()
        .with_prompt(prompt)
        .default(default)
        .interact()
        .map_err(|_| DeploytixVmError::UserCancelled)
}

/// Prompt the user to select from a list of options
#[allow(dead_code)]
pub fn prompt_select(prompt: &str, options: &[&str]) -> Result<usize> {
    FuzzySelect::new()
        .with_prompt(prompt)
        .items(options)
        .interact()
        .map_err(|_| DeploytixVmError::UserCancelled)
}
