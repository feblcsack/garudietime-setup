use std::{
    env, fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

use clap::Parser;
use color_eyre::{Result, eyre::ContextCompat, eyre::WrapErr};
use colored::Colorize;
use indicatif::ProgressBar;
use ini::{Ini, WriteOption};
use inkjet::{
    Highlighter, Language,
    formatter::Terminal,
    theme::{Theme, vendored},
};
use inquire::{Confirm, MultiSelect, Select};
use rand::Rng;
use rayon::prelude::*;
use reqwest::blocking::Client;
use serde::Serialize;
use termcolor::{ColorChoice, StandardStream};
use uuid::Uuid;

use crate::editor_plugins::EditorPlugin;

mod editor_plugins;

#[derive(Parser)]
#[command(version, about, long_about = None)]
struct Cli {
    /// The API key to use
    #[arg(short, long)]
    key: String,

    /// Your GarudieTime server's API URL, e.g. https://example.com/api/hackatime/v1.
    /// Required so heartbeats never go to a server you did not choose.
    #[arg(long)]
    api_url: String,

    /// Skip all prompts and use defaults (quick setup, install for all detected editors)
    #[arg(short, long)]
    yes: bool,

    /// VS Code extension to install, as publisher.name. Defaults to the Hackatime Time Tracker.
    #[arg(long, value_parser = parse_extension_id)]
    vscode_extension: Option<String>,
}

/// The ID is handed to `cmd /C` on Windows, so only allow the characters an ID can have.
fn parse_extension_id(value: &str) -> Result<String, String> {
    let part = |p: &str| {
        !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    };
    match value.split_once('.') {
        Some((publisher, name)) if part(publisher) && part(name) => Ok(value.to_string()),
        _ => Err("expected publisher.name".to_string()),
    }
}

#[derive(Serialize)]
struct Heartbeat {
    #[serde(rename = "type")]
    kind: String,
    time: u64,
    entity: String,
    language: String,
}

fn generate_random_hostname() -> String {
    let mut rng = rand::rng();
    (0..6)
        .map(|_| rng.random_range(b'A'..=b'Z') as char)
        .collect::<String>()
}

fn send_test_heartbeat(api_key: &str, api_url: &str) -> Result<()> {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();

    let heartbeat = Heartbeat {
        kind: "file".to_string(),
        time: timestamp,
        entity: "test.txt".to_string(),
        language: "Text".to_string(),
    };

    let client = Client::new();
    let response = client
        .post(format!("{api_url}/users/current/heartbeats"))
        .bearer_auth(api_key)
        .json(&vec![heartbeat])
        .send()?;

    let status = response.status();
    if status.is_success() {
        Ok(())
    } else {
        let body = response.text().unwrap_or_default();
        Err(color_eyre::eyre::eyre!(
            "Test heartbeat failed ({}): {}",
            status,
            body
        ))
    }
}

fn build_config(api_key: &str, api_url: &str, advanced: bool) -> Result<Ini> {
    let mut conf = Ini::new();

    conf.with_section(Some("settings"))
        .set("api_url", api_url)
        .set("api_key", api_key)
        .set("heartbeat_rate_limit_seconds", "30");

    if advanced {
        let hide_branch = Confirm::new("Hide branch names?")
            .with_default(false)
            .prompt()?;

        let anonymize_hostname = Confirm::new("Anonymize your machine name?")
            .with_default(false)
            .prompt()?;

        if hide_branch {
            conf.with_section(Some("settings"))
                .set("hide_branch_names", "true");
        }

        if anonymize_hostname {
            let hostname = generate_random_hostname();
            conf.with_section(Some("settings"))
                .set("hostname", &hostname);
            println!("{} {}", "Generated hostname:".dimmed(), hostname.cyan());
        }
    }

    Ok(conf)
}

fn validate_api_url(url: &str) -> Result<(), String> {
    if url.starts_with("https://") || url.starts_with("http://") {
        Ok(())
    } else {
        Err("API URL must start with https:// (or http:// for a local server). Copy the command from your GarudieTime setup page.".to_string())
    }
}

/// The GarudieTime site that serves this API URL, for links to its docs.
fn site_url(api_url: &str) -> String {
    let trimmed = api_url.trim_end_matches('/');
    trimmed
        .strip_suffix("/api/hackatime/v1")
        .unwrap_or(trimmed)
        .to_string()
}

/// Copies an existing config aside so the user can go back to it.
fn backup_existing_config(config_path: &std::path::Path) -> Result<Option<PathBuf>> {
    if !config_path.exists() {
        return Ok(None);
    }
    let stamp = current_utc_rfc3339().replace([':', '-'], "");
    let backup_path = config_path.with_file_name(format!(".wakatime.cfg.backup-{stamp}"));
    fs::copy(config_path, &backup_path).wrap_err("Could not back up your existing ~/.wakatime.cfg")?;
    Ok(Some(backup_path))
}

fn validate_api_key(key: &str) -> Result<(), String> {
    let uuid = Uuid::try_parse(key)
        .map_err(|_| "API key must be a valid UUID. Did you copy the command incorrectly?")?;
    if uuid.get_version_num() != 4 {
        return Err("API key must be a valid UUIDv4".to_string());
    }
    Ok(())
}

fn current_utc_rfc3339() -> String {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    let days = timestamp.div_euclid(86_400);
    let seconds_of_day = timestamp.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = seconds_of_day / 3_600;
    let minute = (seconds_of_day % 3_600) / 60;
    let second = seconds_of_day % 60;

    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

fn civil_from_days(days_since_unix_epoch: i64) -> (i64, i64, i64) {
    let z = days_since_unix_epoch + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = month_prime + if month_prime < 10 { 3 } else { -9 };
    let year = year + if month <= 2 { 1 } else { 0 };

    (year, month, day)
}

fn wakatime_home() -> Result<Option<PathBuf>> {
    if let Some(path) = env::var_os("WAKATIME_HOME") {
        if !path.is_empty() {
            return Ok(Some(PathBuf::from(path)));
        }
    }

    Ok(dirs::home_dir())
}

fn wakatime_internal_config_path() -> Result<PathBuf> {
    if let Some(path) = env::var_os("WAKATIME_HOME") {
        if !path.is_empty() {
            return Ok(PathBuf::from(path).join("wakatime-internal.cfg"));
        }
    }

    Ok(wakatime_home()?
        .wrap_err("Could not find home directory")?
        .join(".wakatime")
        .join("wakatime-internal.cfg"))
}

fn seed_ai_logs_last_parsed_at() -> Result<()> {
    let internal_config_path = wakatime_internal_config_path()?;

    if let Some(parent) = internal_config_path.parent() {
        fs::create_dir_all(parent)?;
    }

    let mut conf = if internal_config_path.exists() {
        Ini::load_from_file(&internal_config_path)
            .wrap_err("Could not parse existing WakaTime internal config")?
    } else {
        Ini::new()
    };

    let now = current_utc_rfc3339();
    conf.with_section(Some("internal"))
        .set("ai_logs_last_parsed_at", now);

    let write_opt = WriteOption {
        kv_separator: " = ",
        ..Default::default()
    };
    conf.write_to_file_opt(&internal_config_path, write_opt)?;

    Ok(())
}

fn main() -> Result<()> {
    color_eyre::install()?;
    let cli = Cli::parse();

    if let Err(e) = validate_api_key(&cli.key).and_then(|_| validate_api_url(&cli.api_url)) {
        eprintln!("{} {}", "Error:".red().bold(), e);
        std::process::exit(1);
    }
    let site = site_url(&cli.api_url);

    println!("{}", "Welcome to GarudieTime!".italic());
    if !cli.yes {
        println!();
    }

    let is_advanced = if cli.yes {
        false
    } else {
        let setup_options = vec!["Quick setup", "Advanced setup"];
        let setup_choice = Select::new("Which setup mode would you like?", setup_options)
            .with_starting_cursor(0)
            .prompt()?;
        setup_choice == "Advanced setup"
    };

    let conf = build_config(&cli.key, &cli.api_url, is_advanced)?;

    let write_opt = WriteOption {
        kv_separator: " = ",
        ..Default::default()
    };

    let mut config_string = Vec::new();
    conf.write_to_opt(&mut config_string, write_opt.clone())?;
    config_string.extend_from_slice(b"\n# help with config: https://github.com/wakatime/wakatime-cli/blob/develop/USAGE.md#ini-config-file");
    let generated_config = String::from_utf8(config_string)?;

    println!(
        "\nHere's the {} file I'm planning to write:\n",
        "~/.wakatime.cfg".green()
    );
    print_ini(&generated_config)?;
    println!();

    let write = if cli.yes {
        true
    } else {
        Confirm::new("Should I write this to your WakaTime config?")
            .with_default(true)
            .prompt()?
    };

    if !write {
        eprintln!("{}", "Understood, exiting now.".dimmed());
        return Ok(());
    }

    let config_path = wakatime_home()?
        .wrap_err("Could not find home directory")?
        .join(".wakatime.cfg");

    if let Some(backup_path) = backup_existing_config(&config_path)? {
        println!(
            "{} {}",
            "Your previous config was saved to".dimmed(),
            backup_path.display().to_string().cyan()
        );
        println!(
            "{}",
            "To go back after the hackathon, copy it over ~/.wakatime.cfg.".dimmed()
        );
    }
    conf.write_to_file_opt(&config_path, write_opt)?;
    println!(
        "{} {}\n",
        "✔".green().bold(),
        format!("Config written to {}", config_path.display()).green()
    );

    if let Err(e) = seed_ai_logs_last_parsed_at() {
        eprintln!(
            "{} Could not update WakaTime internal config to skip initial AI activity backfill: {}",
            "Warning:".yellow(),
            e
        );
    }

    let extension = cli
        .vscode_extension
        .as_deref()
        .unwrap_or(editor_plugins::DEFAULT_VSCODE_EXTENSION);
    let all_editors = editor_plugins::all_editors(extension);
    let installed_editors: Vec<_> = all_editors
        .into_par_iter()
        .filter(|e| e.is_installed())
        .collect();

    if installed_editors.is_empty() {
        println!("{}", "No supported editors found.".dimmed());
    } else {
        let editor_names: Vec<String> = installed_editors.iter().map(|e| e.name()).collect();
        let selections = if cli.yes {
            editor_names.clone()
        } else {
            let all_selected: Vec<usize> = (0..editor_names.len()).collect();
            MultiSelect::new("Which editors should I set up for GarudieTime?", editor_names)
                .with_default(&all_selected)
                .prompt()?
        };

        if !selections.is_empty() {
            let selected_editors: Vec<_> = installed_editors
                .iter()
                .filter(|e| selections.contains(&e.name()))
                .collect();
            install_plugins(selected_editors);
        } else {
            println!(
                "\n{}",
                "No editors selected, skipping editor plugin installation.".dimmed()
            );
        }
    }

    if extension == editor_plugins::DEFAULT_VSCODE_EXTENSION {
        println!(
            "{} In VS Code or Cursor, do not use the extension's \"Hackatime Login\" button: it signs in to a different server. You are already connected.",
            "▲".yellow()
        );
    }
    println!(
        "Instructions for other editors: {}",
        format!("{site}/docs").underline().cyan()
    );
    println!(
        "{}",
        "hint: if time isn't being tracked, restart your editor first, then ask a Garuda Hacks mentor."
            .dimmed()
    );

    if let Err(e) = send_test_heartbeat(&cli.key, &cli.api_url) {
        eprintln!("{} {}", "Warning:".yellow(), e);
    }

    Ok(())
}

fn install_plugins(selected_editors: Vec<&Box<dyn EditorPlugin>>) {
    for editor in selected_editors {
        let name = editor.name();
        let pb = ProgressBar::new_spinner();
        pb.set_message(format!("Installing for {name}..."));
        pb.enable_steady_tick(std::time::Duration::from_millis(80));

        match editor.install() {
            Ok(warning) => {
                pb.finish_with_message(format!("{} Installed for {}", "✔".green(), name));
                if let Some(msg) = warning {
                    eprintln!("  {} {}", "▲".yellow(), msg);
                }
            }
            Err(e) => pb.finish_with_message(format!("{} {} failed: {}", "✘".red(), name, e)),
        }
    }

    println!(
        "\n{}",
        "Done! You can now code in your editor to track your time.".bold()
    );
}

fn print_ini(ini: &str) -> Result<()> {
    let mut highlighter = Highlighter::new();
    let theme = Theme::from_helix(vendored::AYU_DARK)?;

    let term_width = terminal_size::terminal_size().map_or(80, |(w, _)| w.0 as usize);
    let content_width = term_width.saturating_sub(4).max(20);
    let border_width = content_width + 2;

    println!("┌{}┐", "─".repeat(border_width));

    for line in ini.lines() {
        let line_len = line.chars().count();
        if line_len <= content_width {
            print!("│ ");
            let stream = StandardStream::stdout(ColorChoice::Always);
            let formatter = Terminal::new(theme.clone(), stream);
            highlighter.highlight_to_writer(
                Language::Ini,
                &formatter,
                line,
                &mut std::io::sink(),
            )?;
            let padding = content_width - line_len;
            println!("{} │", " ".repeat(padding));
        } else {
            let mut remaining = line;
            while !remaining.is_empty() {
                let chunk: String = remaining.chars().take(content_width).collect();
                let chunk_len = chunk.chars().count();
                remaining = &remaining[chunk.len()..];

                print!("│ ");
                let stream = StandardStream::stdout(ColorChoice::Always);
                let formatter = Terminal::new(theme.clone(), stream);
                highlighter.highlight_to_writer(
                    Language::Ini,
                    &formatter,
                    &chunk,
                    &mut std::io::sink(),
                )?;
                let padding = content_width - chunk_len;
                println!("{} │", " ".repeat(padding));
            }
        }
    }

    println!("└{}┘", "─".repeat(border_width));

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn site_url_strips_the_api_path() {
        assert_eq!(site_url("https://time.example.com/api/hackatime/v1"), "https://time.example.com");
        assert_eq!(site_url("http://localhost:3002/api/hackatime/v1/"), "http://localhost:3002");
    }

    #[test]
    fn extension_id_must_be_publisher_dot_name() {
        assert!(parse_extension_id("garudahacks.garudietime").is_ok());
        assert!(parse_extension_id("garudietime").is_err());
        assert!(parse_extension_id("a.b & calc").is_err());
    }

    #[test]
    fn api_url_must_be_http() {
        assert!(validate_api_url("https://time.example.com/api/hackatime/v1").is_ok());
        assert!(validate_api_url("time.example.com").is_err());
    }

    #[test]
    fn existing_config_is_backed_up() {
        let dir = std::env::temp_dir().join(format!("garudie-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let config = dir.join(".wakatime.cfg");
        assert!(backup_existing_config(&config).unwrap().is_none());
        fs::write(&config, "[settings]\napi_key = old\n").unwrap();
        let backup = backup_existing_config(&config).unwrap().unwrap();
        assert_eq!(fs::read_to_string(backup).unwrap(), "[settings]\napi_key = old\n");
        fs::remove_dir_all(dir).unwrap();
    }
}
