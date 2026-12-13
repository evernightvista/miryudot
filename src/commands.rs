use std::env;
use std::fmt::Display;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::fsutil;
use crate::i18n::I18n;
use crate::paths::{Paths, BACKUP_PREFIX};

/// Install the shipped niri and Noctalia configuration files, backing up
/// existing ones into `~/.config/miryu-dot-backup-<date>` first.
pub fn install(paths: &Paths, i18n: &I18n) -> Result<(), String> {
    let niri_source = paths.niri_source();
    let noctalia_source = paths.noctalia_source();
    for source in [&niri_source, &noctalia_source] {
        if !source.is_dir() {
            return Err(wrap_path(
                i18n,
                "Source directory not found: {path}",
                source,
            ));
        }
    }

    println!("{}", i18n.t("Installing configuration files"));

    let niri = paths.niri_config();
    let noctalia = paths.noctalia_state();
    let existing: Vec<(PathBuf, &str)> = [(niri.clone(), "niri"), (noctalia.clone(), "noctalia")]
        .into_iter()
        .filter(|(path, _)| fsutil::exists(path))
        .collect();

    if !existing.is_empty() {
        let backup = paths.backup_dir();
        fs::create_dir_all(&backup)
            .map_err(|error| wrap_error(i18n, "failed to create directory {path}: {error}", &backup, error))?;

        for (path, name) in existing {
            let target = fsutil::unique_path(backup.join(name));
            println!(
                "{}",
                i18n.tf(
                    "Backing up {path} to {target}",
                    &[
                        ("path", &path.display().to_string()),
                        ("target", &target.display().to_string())
                    ]
                )
            );
            fsutil::move_path(&path, &target)
                .map_err(|error| wrap_error(i18n, "failed to move {path}: {error}", &path, error))?;
        }
    }

    fsutil::copy_all(&niri_source, &niri)
        .map_err(|error| wrap_error(i18n, "failed to copy {path}: {error}", &niri_source, error))?;
    println!(
        "{}",
        wrap_path(i18n, "Installed niri configuration to {path}", &niri)
    );

    fsutil::copy_all(&noctalia_source, &noctalia).map_err(|error| {
        wrap_error(i18n, "failed to copy {path}: {error}", &noctalia_source, error)
    })?;
    println!(
        "{}",
        wrap_path(i18n, "Installed Noctalia state to {path}", &noctalia)
    );

    for target in [&niri, &noctalia] {
        fsutil::make_scripts_executable(target).map_err(|error| {
            wrap_error(
                i18n,
                "failed to set executable permissions on {path}: {error}",
                target,
                error,
            )
        })?;
    }

    println!("{}", i18n.t("Installation finished"));
    Ok(())
}

/// Remove both configuration directories, keeping every backup.
pub fn remove(paths: &Paths, i18n: &I18n) -> Result<(), String> {
    remove_target(&paths.niri_config(), i18n)?;
    remove_target(&paths.noctalia_state(), i18n)?;
    Ok(())
}

/// Remove both configuration directories and every backup.
pub fn prune(paths: &Paths, i18n: &I18n) -> Result<(), String> {
    let config_dir = paths.config_dir();
    let mut found_backup = false;

    if let Ok(entries) = fs::read_dir(&config_dir) {
        let mut backups: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .filter(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with(BACKUP_PREFIX)
            })
            .map(|entry| entry.path())
            .filter(|path| fsutil::exists(path))
            .collect();
        backups.sort();

        for backup in backups {
            fsutil::remove(&backup)
                .map_err(|error| wrap_error(i18n, "failed to remove {path}: {error}", &backup, error))?;
            println!("{}", wrap_path(i18n, "Removed backup {path}", &backup));
            found_backup = true;
        }
    }

    if !found_backup {
        println!("{}", i18n.t("No backups found"));
    }

    remove_target(&paths.niri_config(), i18n)?;
    remove_target(&paths.noctalia_state(), i18n)?;
    println!("{}", i18n.t("Prune finished"));
    Ok(())
}

/// Copy new and changed `.kdl` files from the package into `~/.config/niri`.
pub fn update(paths: &Paths, i18n: &I18n) -> Result<(), String> {
    let source = paths.niri_source();
    if !source.is_dir() {
        return Err(wrap_path(
            i18n,
            "Source directory not found: {path}",
            &source,
        ));
    }

    let target = paths.niri_config();
    if !target.is_dir() {
        return Err(wrap_path(
            i18n,
            "Configuration is not installed, run 'miryudot install' first: {path}",
            &target,
        ));
    }

    println!(
        "{}",
        wrap_path(i18n, "Updating .kdl files from {path}", &source)
    );

    let files = fsutil::collect_kdl(&source)
        .map_err(|error| wrap_error(i18n, "failed to read {path}: {error}", &source, error))?;
    let mut changed = 0usize;

    for relative in &files {
        let from = source.join(relative);
        let to = target.join(relative);
        let new_content = fs::read(&from)
            .map_err(|error| wrap_error(i18n, "failed to read {path}: {error}", &from, error))?;

        if fsutil::exists(&to) {
            let old_content = fs::read(&to)
                .map_err(|error| wrap_error(i18n, "failed to read {path}: {error}", &to, error))?;
            if old_content == new_content {
                continue;
            }
            if is_preserved(relative) {
                println!("{}", wrap_path(i18n, "Preserved user file: {path}", &to));
                continue;
            }
            fsutil::copy_all(&from, &to)
                .map_err(|error| wrap_error(i18n, "failed to copy {path}: {error}", &from, error))?;
            println!("{}", wrap_path(i18n, "Updated {path}", &to));
        } else {
            fsutil::copy_all(&from, &to)
                .map_err(|error| wrap_error(i18n, "failed to copy {path}: {error}", &from, error))?;
            println!("{}", wrap_path(i18n, "Added {path}", &to));
        }
        changed += 1;
    }

    if let Ok(local_files) = fsutil::collect_kdl(&target) {
        for relative in local_files {
            if !files.contains(&relative) {
                println!(
                    "{}",
                    wrap_path(
                        i18n,
                        "Orphaned file (kept): {path}",
                        &target.join(&relative)
                    )
                );
            }
        }
    }

    if changed == 0 {
        println!("{}", i18n.t("Configuration is already up to date"));
    } else {
        println!("{}", i18n.t("Update finished"));
    }
    Ok(())
}

/// Validate `~/.config/niri/config.kdl` with `niri validate` when niri is
/// available, otherwise check the KDL syntax of the file.
pub fn validate(paths: &Paths, i18n: &I18n) -> Result<(), String> {
    let config = paths.niri_config().join("config.kdl");
    if !config.is_file() {
        return Err(wrap_path(
            i18n,
            "Configuration file not found: {path}",
            &config,
        ));
    }

    if let Some(niri) = find_in_path("niri") {
        if let Ok(output) = Command::new(niri)
            .arg("validate")
            .arg("-c")
            .arg(&config)
            .output()
        {
            if output.status.success() {
                println!(
                    "{}",
                    wrap_path(i18n, "Configuration is valid: {path}", &config)
                );
                return Ok(());
            }

            let mut detail = String::from_utf8_lossy(&output.stderr).trim().to_string();
            if detail.is_empty() {
                detail = String::from_utf8_lossy(&output.stdout).trim().to_string();
            }
            if detail.is_empty() {
                detail = i18n.t("niri validation failed");
            }
            return Err(format!(
                "{}\n{}",
                wrap_path(i18n, "Configuration is invalid: {path}", &config),
                detail
            ));
        }
    }

    println!(
        "{}",
        i18n.t("niri was not found, checking the KDL syntax only")
    );

    let text = fs::read_to_string(&config)
        .map_err(|error| wrap_error(i18n, "failed to read {path}: {error}", &config, error))?;

    match kdl::KdlDocument::parse_v1(&text) {
        Ok(_) => {
            println!(
                "{}",
                wrap_path(i18n, "Configuration is valid: {path}", &config)
            );
            Ok(())
        }
        Err(error) => Err(format!(
            "{}\n{}",
            wrap_path(i18n, "Configuration is invalid: {path}", &config),
            error
        )),
    }
}

/// Files the Miryu niri config marks as user-owned and that `update` must not
/// overwrite (see `niri/.module.toml`).
fn is_preserved(relative: &Path) -> bool {
    let name = relative
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();

    name.contains("__custom__") || name == "monitor.kdl" || name == "effects.kdl"
}

fn remove_target(path: &Path, i18n: &I18n) -> Result<(), String> {
    if !fsutil::exists(path) {
        println!(
            "{}",
            wrap_path(i18n, "{path} does not exist, nothing to remove", path)
        );
        return Ok(());
    }

    fsutil::remove(path)
        .map_err(|error| wrap_error(i18n, "failed to remove {path}: {error}", path, error))?;
    println!("{}", wrap_path(i18n, "Removed {path}", path));
    Ok(())
}

fn wrap_path(i18n: &I18n, message: &str, path: &Path) -> String {
    i18n.tf(message, &[("path", &path.display().to_string())])
}

fn wrap_error(i18n: &I18n, message: &str, path: &Path, error: impl Display) -> String {
    i18n.tf(
        message,
        &[
            ("path", &path.display().to_string()),
            ("error", &error.to_string()),
        ],
    )
}

fn find_in_path(name: &str) -> Option<PathBuf> {
    let paths = env::var_os("PATH")?;
    env::split_paths(&paths)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn sandbox() -> (TempDir, Paths) {
        let id = COUNTER.fetch_add(1, Ordering::SeqCst);
        let root = env::temp_dir().join(format!("miryudot-test-{}-{}", std::process::id(), id));
        let _ = fs::remove_dir_all(&root);
        let home = root.join("home");
        let source = root.join("source");
        fs::create_dir_all(source.join("niri")).unwrap();
        fs::create_dir_all(source.join("noctalia")).unwrap();
        fs::write(source.join("niri/config.kdl"), "layout {\n    gaps 12\n}\n").unwrap();
        fs::write(source.join("niri/binds.kdl"), "binds {\n}\n").unwrap();
        fs::write(source.join("noctalia/settings.json"), "{}\n").unwrap();
        (TempDir { root }, Paths::with_root(home, source))
    }

    struct TempDir {
        root: PathBuf,
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    fn i18n() -> I18n {
        I18n::for_code("en")
    }

    #[test]
    fn install_copies_files_without_backup() {
        let (_temp, paths) = sandbox();
        install(&paths, &i18n()).unwrap();

        assert!(paths.niri_config().join("config.kdl").is_file());
        assert!(paths.niri_config().join("binds.kdl").is_file());
        assert!(paths.noctalia_state().join("settings.json").is_file());
        assert!(!paths.backup_dir().exists());
    }

    #[test]
    fn install_makes_shell_scripts_executable() {
        use std::os::unix::fs::PermissionsExt;

        let (_temp, paths) = sandbox();
        fs::create_dir_all(paths.niri_source().join("scripts")).unwrap();
        fs::write(
            paths.niri_source().join("scripts/helper.sh"),
            "#!/bin/sh\n",
        )
        .unwrap();
        fs::create_dir_all(paths.noctalia_source().join("scripts")).unwrap();
        fs::write(
            paths.noctalia_source().join("scripts/hook.sh"),
            "#!/bin/sh\n",
        )
        .unwrap();

        install(&paths, &i18n()).unwrap();

        for script in [
            paths.niri_config().join("scripts/helper.sh"),
            paths.noctalia_state().join("scripts/hook.sh"),
        ] {
            let mode = fs::metadata(&script).unwrap().permissions().mode();
            assert_eq!(mode & 0o111, 0o111, "{script:?} is not executable");
        }
    }

    #[test]
    fn install_backs_up_existing_configuration() {
        let (_temp, paths) = sandbox();
        fs::create_dir_all(paths.niri_config()).unwrap();
        fs::write(paths.niri_config().join("config.kdl"), "// old\n").unwrap();
        fs::create_dir_all(paths.noctalia_state()).unwrap();

        install(&paths, &i18n()).unwrap();

        let backup = paths.backup_dir();
        assert!(backup.join("niri/config.kdl").is_file());
        assert!(backup.join("noctalia").is_dir());
        assert_eq!(
            fs::read_to_string(paths.niri_config().join("config.kdl")).unwrap(),
            "layout {\n    gaps 12\n}\n"
        );
    }

    #[test]
    fn remove_keeps_backups() {
        let (_temp, paths) = sandbox();
        fs::create_dir_all(paths.niri_config()).unwrap();
        fs::create_dir_all(paths.noctalia_state()).unwrap();
        fs::create_dir_all(paths.backup_dir()).unwrap();
        fs::write(paths.backup_dir().join("note"), "keep").unwrap();

        remove(&paths, &i18n()).unwrap();

        assert!(!paths.niri_config().exists());
        assert!(!paths.noctalia_state().exists());
        assert!(paths.backup_dir().join("note").is_file());
    }

    #[test]
    fn prune_removes_configuration_and_backups() {
        let (_temp, paths) = sandbox();
        fs::create_dir_all(paths.niri_config()).unwrap();
        fs::create_dir_all(paths.noctalia_state()).unwrap();
        fs::create_dir_all(paths.backup_dir()).unwrap();
        let old_backup = paths.config_dir().join("miryu-dot-backup-2000-01-01");
        fs::create_dir_all(&old_backup).unwrap();

        prune(&paths, &i18n()).unwrap();

        assert!(!paths.niri_config().exists());
        assert!(!paths.noctalia_state().exists());
        assert!(!paths.backup_dir().exists());
        assert!(!old_backup.exists());
    }

    #[test]
    fn update_only_copies_changed_kdl_files() {
        let (_temp, paths) = sandbox();
        install(&paths, &i18n()).unwrap();

        fs::write(paths.niri_config().join("config.kdl"), "// edited\n").unwrap();
        fs::write(paths.niri_source().join("binds.kdl"), "binds {\n    Mod+Q { quit; }\n}\n").unwrap();
        fs::write(paths.niri_source().join("extra.kdl"), "// extra\n").unwrap();

        update(&paths, &i18n()).unwrap();

        assert_eq!(
            fs::read_to_string(paths.niri_config().join("config.kdl")).unwrap(),
            "layout {\n    gaps 12\n}\n"
        );
        assert!(fs::read_to_string(paths.niri_config().join("binds.kdl"))
            .unwrap()
            .contains("quit"));
        assert!(paths.niri_config().join("extra.kdl").is_file());
    }

    #[test]
    fn validate_accepts_valid_kdl() {
        let (_temp, paths) = sandbox();
        install(&paths, &i18n()).unwrap();
        validate(&paths, &i18n()).unwrap();
    }

    #[test]
    fn validate_rejects_broken_kdl() {
        let (_temp, paths) = sandbox();
        install(&paths, &i18n()).unwrap();
        fs::write(
            paths.niri_config().join("config.kdl"),
            "layout {\n    gaps\n",
        )
        .unwrap();
        assert!(validate(&paths, &i18n()).is_err());
    }
}
