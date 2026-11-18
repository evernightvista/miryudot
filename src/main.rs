mod commands;
mod fsutil;
mod help;
mod i18n;
mod paths;

use std::ffi::OsString;
use std::process::ExitCode;

use clap::{Arg, Command};

use crate::i18n::I18n;
use crate::paths::Paths;

/// Handling for `--help`, `--version` and a bare invocation, done before clap
/// so that all headings and descriptions can be translated.
enum Early {
    Help(Option<String>),
    Version,
    Bare,
}

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().collect();
    let explicit_lang = find_lang_argument(&args);
    let i18n = I18n::detect(explicit_lang.as_deref());

    match early_action(&args) {
        Some(Early::Help(Some(command))) => {
            help::print_command(&command, &i18n);
            return ExitCode::SUCCESS;
        }
        Some(Early::Help(None)) | Some(Early::Bare) => {
            help::print_root(&i18n);
            return ExitCode::SUCCESS;
        }
        Some(Early::Version) => {
            println!("miryudot {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        None => {}
    }

    let matches = match build_cli(&i18n).try_get_matches_from(&args) {
        Ok(matches) => matches,
        Err(error) => return report_cli_error(&error, &i18n),
    };

    let paths = match Paths::from_env() {
        Ok(paths) => paths,
        Err(message) => {
            eprintln!("{} {}", i18n.t("Error:"), i18n.t(&message));
            return ExitCode::FAILURE;
        }
    };

    let result = match matches.subcommand() {
        Some(("install", _)) => commands::install(&paths, &i18n),
        Some(("remove", _)) => commands::remove(&paths, &i18n),
        Some(("prune", _)) => commands::prune(&paths, &i18n),
        Some(("update", _)) => commands::update(&paths, &i18n),
        Some(("validate", _)) => commands::validate(&paths, &i18n),
        _ => unreachable!("clap requires a subcommand"),
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{} {}", i18n.t("Error:"), message);
            ExitCode::FAILURE
        }
    }
}

fn build_cli(i18n: &I18n) -> Command {
    Command::new("miryudot")
        .version(env!("CARGO_PKG_VERSION"))
        .about(i18n.t("manage the Miryu configuration for niri and Noctalia"))
        .subcommand_required(true)
        .disable_help_flag(true)
        .disable_version_flag(true)
        .disable_help_subcommand(true)
        .arg(
            Arg::new("lang")
                .long("lang")
                .value_name("LANG")
                .global(true)
                .help(i18n.t("language for messages")),
        )
        .subcommand(
            Command::new("install")
                .about(i18n.t("install the niri and Noctalia configuration files")),
        )
        .subcommand(
            Command::new("remove")
                .about(i18n.t("remove the configuration files but keep the backups")),
        )
        .subcommand(
            Command::new("prune")
                .about(i18n.t("remove the configuration files and all backups")),
        )
        .subcommand(
            Command::new("update")
                .about(i18n.t("update the .kdl files of the niri configuration")),
        )
        .subcommand(
            Command::new("validate").about(i18n.t("validate ~/.config/niri/config.kdl")),
        )
}

/// Render clap's parse errors with localized messages instead of clap's
/// built-in English text.
fn report_cli_error(error: &clap::Error, i18n: &I18n) -> ExitCode {
    use clap::error::{ContextKind, ContextValue, ErrorKind};

    let context = |kind: ContextKind| match error.get(kind) {
        Some(ContextValue::String(value)) => Some(value.clone()),
        Some(ContextValue::Strings(values)) => Some(values.join(", ")),
        _ => None,
    };

    let message = match error.kind() {
        ErrorKind::UnknownArgument | ErrorKind::InvalidSubcommand => {
            let name = context(ContextKind::InvalidSubcommand)
                .or_else(|| context(ContextKind::InvalidArg))
                .unwrap_or_default();
            let mut text = i18n.tf("Unknown command or option: {name}", &[("name", &name)]);

            if let Some(suggestion) = context(ContextKind::SuggestedSubcommand)
                .or_else(|| context(ContextKind::SuggestedArg))
                .or_else(|| context(ContextKind::SuggestedCommand))
            {
                text.push('\n');
                text.push_str(&i18n.tf("Did you mean {name}?", &[("name", &suggestion)]));
            }
            text
        }
        ErrorKind::InvalidValue
        | ErrorKind::ValueValidation
        | ErrorKind::NoEquals
        | ErrorKind::WrongNumberOfValues => {
            let option = context(ContextKind::InvalidArg)
                .unwrap_or_else(|| i18n.t("value"));
            i18n.tf("A value is required for {option}", &[("option", &option)])
        }
        _ => i18n.t("Invalid command line"),
    };

    eprintln!("{} {}", i18n.t("Error:"), message);
    eprintln!();
    eprintln!(
        "{}",
        i18n.tf(
            "Usage: {usage}",
            &[("usage", "miryudot [OPTIONS] <COMMAND>")]
        )
    );
    eprintln!();
    eprintln!("{}", i18n.t("For more information, try '--help'."));

    ExitCode::from(2)
}

fn early_action(args: &[OsString]) -> Option<Early> {
    let arguments: Vec<String> = args
        .iter()
        .skip(1)
        .filter_map(|arg| arg.to_str().map(str::to_owned))
        .collect();

    let positionals = positionals(&arguments);
    let help_flag = arguments.iter().any(|arg| arg == "-h" || arg == "--help");
    let help_command = positionals.first().map(String::as_str) == Some("help");

    if help_flag || help_command {
        let target = if help_command {
            positionals.get(1)
        } else {
            positionals.first()
        };
        let target = target.filter(|name| help::is_command(name)).cloned();
        return Some(Early::Help(target));
    }

    if arguments.iter().any(|arg| arg == "-V" || arg == "--version") {
        return Some(Early::Version);
    }

    if is_bare(&arguments) {
        return Some(Early::Bare);
    }

    None
}

/// True for `miryudot` with no arguments or only the `--lang` option.
fn is_bare(arguments: &[String]) -> bool {
    match arguments {
        [] => true,
        [option] => option.starts_with("--lang="),
        [option, _] => option == "--lang",
        _ => false,
    }
}

/// Collect non-flag arguments, skipping values of options such as `--lang`.
fn positionals(arguments: &[String]) -> Vec<String> {
    let mut values = Vec::new();
    let mut skip_next = false;

    for argument in arguments {
        if skip_next {
            skip_next = false;
            continue;
        }
        if argument == "--lang" {
            skip_next = true;
            continue;
        }
        if argument.starts_with('-') {
            continue;
        }
        values.push(argument.clone());
    }
    values
}

/// Look for `--lang <value>` or `--lang=<value>` before clap runs, so the
/// help and about texts can already be translated.
fn find_lang_argument(args: &[OsString]) -> Option<String> {
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        let Some(arg) = arg.to_str() else {
            continue;
        };
        if let Some(value) = arg.strip_prefix("--lang=") {
            return Some(value.to_string());
        }
        if arg == "--lang" {
            return iter.next().and_then(|value| value.to_str()).map(str::to_owned);
        }
    }
    None
}
