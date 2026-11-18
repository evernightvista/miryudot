use crate::i18n::I18n;

const COMMANDS: [&str; 5] = ["install", "remove", "prune", "update", "validate"];

pub fn is_command(name: &str) -> bool {
    COMMANDS.contains(&name)
}

fn about(command: &str, i18n: &I18n) -> String {
    let message = match command {
        "install" => "install the niri and Noctalia configuration files",
        "remove" => "remove the configuration files but keep the backups",
        "prune" => "remove the configuration files and all backups",
        "update" => "update the .kdl files of the niri configuration",
        _ => "validate ~/.config/niri/config.kdl",
    };
    i18n.t(message)
}

pub fn print_root(i18n: &I18n) {
    println!(
        "{}",
        i18n.t("manage the Miryu configuration for niri and Noctalia")
    );
    println!();
    println!(
        "{}",
        i18n.tf(
            "Usage: {usage}",
            &[("usage", "miryudot [OPTIONS] <COMMAND>")]
        )
    );
    println!();
    println!("{}", i18n.t("Commands:"));

    let mut rows: Vec<(String, String)> = COMMANDS
        .iter()
        .map(|command| (command.to_string(), about(command, i18n)))
        .collect();
    rows.push((
        "help".to_string(),
        i18n.t("Print this message or the help of the given subcommand(s)"),
    ));
    print_rows(&rows);

    println!();
    print_options(i18n);
}

pub fn print_command(command: &str, i18n: &I18n) {
    println!("{}", about(command, i18n));
    println!();

    let usage = format!("miryudot {command} [OPTIONS]");
    println!("{}", i18n.tf("Usage: {usage}", &[("usage", &usage)]));
    println!();

    print_options(i18n);
}

fn print_options(i18n: &I18n) {
    println!("{}", i18n.t("Options:"));
    let rows = [
        ("--lang <LANG>".to_string(), i18n.t("language for messages")),
        ("-h, --help".to_string(), i18n.t("Print help")),
        ("-V, --version".to_string(), i18n.t("Print version")),
    ];
    print_rows(&rows);
}

fn print_rows(rows: &[(String, String)]) {
    let width = rows
        .iter()
        .map(|(name, _)| name.chars().count())
        .max()
        .unwrap_or(0);

    for (name, description) in rows {
        let padding = width - name.chars().count();
        println!("  {name}{:padding$}  {description}", "", padding = padding);
    }
}
