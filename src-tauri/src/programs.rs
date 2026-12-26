use std::{
    env,
    path::{Path, PathBuf},
    process::Stdio,
};
use tokio::process::Command;

/// Desktop apps don't inherit the shell's `PATH` on every platform, so the usual install
/// locations are searched as well.
pub fn find(
    names: &[&str],
    home_directories: &[&str],
    other_directories: &[PathBuf],
) -> Option<PathBuf> {
    let mut directories: Vec<PathBuf> = env::var_os("PATH")
        .map(|path| env::split_paths(&path).collect())
        .unwrap_or_default();
    if let Some(home) = env::home_dir() {
        directories.push(home.join(".local/bin"));
        directories.extend(
            home_directories
                .iter()
                .map(|directory| home.join(directory)),
        );
    }
    if cfg!(unix) {
        directories.extend(["/usr/local/bin", "/opt/homebrew/bin"].map(PathBuf::from));
        directories.extend_from_slice(other_directories);
    }
    directories
        .iter()
        .flat_map(|directory| names.iter().map(|name| directory.join(name)))
        .find(|path| path.is_file())
}

pub fn background_command(program: &Path) -> Command {
    let mut command = Command::new(program);
    command
        .current_dir(env::temp_dir())
        .stdin(Stdio::null())
        .kill_on_drop(true);
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}
