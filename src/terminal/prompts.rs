//! Administrator prompts shared by first boot and CLI account commands.

use tokio::sync::watch;
use zeroize::Zeroizing;

use super::stderr_raw;
use crate::{config, terminal};

pub struct FirstAdminCredentials {
    pub username: String,
    pub display_name: Option<String>,
    pub password: Zeroizing<String>,
}

pub fn prompt_password(
    input: &terminal::input::Input,
    settings: &config::Settings,
) -> anyhow::Result<Zeroizing<String>> {
    let minimum = settings.accounts.min_password_length;
    let prompt = format!("Admin password (at least {minimum} characters): ");
    loop {
        let password = input.line(&prompt, true)?;
        if let Err(error) = crate::validation::validate_password(&password, settings) {
            stderr_raw(format_args!(
                "{}. Use at least {minimum} characters or Esc to cancel.\r\n",
                terminal::display_text(&error.to_string())
            ));
            continue;
        }
        let confirm = input.line("Confirm admin password: ", true)?;
        if *password != *confirm {
            stderr_raw(format_args!(
                "Passwords do not match; retry or Esc to cancel.\r\n"
            ));
            continue;
        }
        return Ok(password);
    }
}

#[derive(Clone, Copy)]
pub enum AdminPrompt {
    Startup,
    Command { first_admin: bool },
}

pub fn prompt_credentials(
    settings: &config::Settings,
    shutdown: watch::Receiver<bool>,
    prompt: AdminPrompt,
) -> anyhow::Result<FirstAdminCredentials> {
    let input = terminal::input::Input::open(shutdown)?;
    let first_admin = match prompt {
        AdminPrompt::Startup => true,
        AdminPrompt::Command { first_admin } => first_admin,
    };
    let username = loop {
        let username = input.line("Admin username: ", false)?;
        match crate::validation::normalize_registration_username(
            &username,
            settings.accounts.max_username_len,
            first_admin,
        ) {
            Ok(username) => break username,
            Err(error) => stderr_raw(format_args!(
                "{}; retry or Esc to cancel.\r\n",
                terminal::display_text(&error.to_string())
            )),
        }
    };
    let display = if matches!(prompt, AdminPrompt::Startup) {
        input.line("Admin display name (optional): ", false)?
    } else {
        Zeroizing::new(String::new())
    };
    let display = display.trim();
    if !display.is_empty() {
        crate::validation::validate_profile_text(display, "", settings)?;
    }
    let password = prompt_password(&input, settings)?;
    Ok(FirstAdminCredentials {
        username,
        display_name: (!display.is_empty()).then(|| display.to_owned()),
        password,
    })
}
