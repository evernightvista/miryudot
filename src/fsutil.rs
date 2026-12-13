use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// True also for dangling symlinks, unlike `Path::exists`.
pub fn exists(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

/// Recursively copy a file, directory or symlink, preserving permissions.
pub fn copy_all(src: &Path, dst: &Path) -> io::Result<()> {
    let meta = fs::symlink_metadata(src)?;

    if meta.file_type().is_symlink() {
        let target = fs::read_link(src)?;
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent)?;
        }
        if exists(dst) {
            remove(dst)?;
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(&target, dst)?;
        return Ok(());
    }

    if meta.is_dir() {
        fs::create_dir_all(dst)?;
        for entry in fs::read_dir(src)? {
            let entry = entry?;
            copy_all(&entry.path(), &dst.join(entry.file_name()))?;
        }
        fs::set_permissions(dst, meta.permissions())?;
        return Ok(());
    }

    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::copy(src, dst)?;
    fs::set_permissions(dst, meta.permissions())?;
    Ok(())
}

/// Move a path, falling back to copy + delete across filesystems.
pub fn move_path(src: &Path, dst: &Path) -> io::Result<()> {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)?;
    }
    if fs::rename(src, dst).is_ok() {
        return Ok(());
    }
    copy_all(src, dst)?;
    remove(src)
}

/// Remove a file, symlink or directory tree.
pub fn remove(path: &Path) -> io::Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if meta.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

/// Return `base` if it does not exist yet, otherwise `base.1`, `base.2`, ...
pub fn unique_path(base: PathBuf) -> PathBuf {
    if !exists(&base) {
        return base;
    }
    let name = base
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "backup".to_string());

    let mut counter = 1;
    loop {
        let candidate = base.with_file_name(format!("{name}.{counter}"));
        if !exists(&candidate) {
            return candidate;
        }
        counter += 1;
    }
}

/// Give every `.sh` file below `dir` executable permission for all users.
pub fn make_scripts_executable(dir: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;

    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let path = entry.path();

        if file_type.is_dir() {
            make_scripts_executable(&path)?;
        } else if file_type.is_file()
            && path.extension().map(|ext| ext == "sh").unwrap_or(false)
        {
            let mode = entry.metadata()?.permissions().mode();
            fs::set_permissions(&path, fs::Permissions::from_mode(mode | 0o111))?;
        }
    }
    Ok(())
}

/// Collect all `.kdl` files below `root` as paths relative to `root`, sorted.
pub fn collect_kdl(root: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    walk(root, root, &mut files)?;
    files.sort();
    Ok(files)
}

fn walk(root: &Path, dir: &Path, files: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let path = entry.path();

        if file_type.is_dir() {
            walk(root, &path, files)?;
        } else if file_type.is_file()
            && path.extension().map(|ext| ext == "kdl").unwrap_or(false)
        {
            if let Ok(relative) = path.strip_prefix(root) {
                files.push(relative.to_path_buf());
            }
        }
    }
    Ok(())
}
