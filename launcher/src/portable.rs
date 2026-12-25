//! Portable mode: keeps launcher and game data beside the executable without a wrapper script.
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Resolved portable root and its `launcher` / `game` data directories.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PortableRoots {
    pub root: PathBuf,
    pub launcher: PathBuf,
    pub game: PathBuf,
}

static PORTABLE_ROOT: OnceLock<Option<PathBuf>> = OnceLock::new();

fn plain(path: PathBuf) -> PathBuf {
    match path.to_str().and_then(|p| p.strip_prefix(r"\\?\")) {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => PathBuf::from(rest),
        _ => path,
    }
}

fn env_set(key: &str) -> bool {
    std::env::var_os(key).is_some_and(|v| !v.is_empty())
}

fn is_portable_root(root: &Path) -> bool {
    (root.join("launcher").is_dir() && root.join("game").is_dir())
        || root.join(".portable").exists()
}

/// Detects a portable layout from the executable path:
/// - `<ROOT>/horizon-launcher(.exe)`
/// - `<ROOT>/bin/horizon-launcher(.exe)`
///
/// Activated when `<ROOT>` contains both `launcher/` and `game/`, or a `.portable` marker.
pub fn detect_from_exe(exe: &Path) -> Option<PortableRoots> {
    let exe_dir = exe.parent()?;
    let mut candidates = vec![exe_dir.to_path_buf()];
    if exe_dir
        .file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case("bin"))
    {
        if let Some(parent) = exe_dir.parent() {
            candidates.push(parent.to_path_buf());
        }
    }

    for candidate in candidates {
        let root = plain(candidate);
        if is_portable_root(&root) {
            return Some(PortableRoots {
                launcher: root.join("launcher"),
                game: root.join("game"),
                root,
            });
        }
    }
    None
}

/// Initializes portable mode once on the single entry thread before worker threads start.
/// Existing `HORIZON_LAUNCHER_HOME` or `HORIZON_HOME` overrides always win.
pub fn init_from_env() {
    PORTABLE_ROOT.get_or_init(|| {
        if cfg!(test) || env_set("HORIZON_LAUNCHER_HOME") || env_set("HORIZON_HOME") {
            return None;
        }
        let exe = std::env::current_exe().ok()?;
        let roots = detect_from_exe(&exe)?;
        let _ = fs::create_dir_all(&roots.launcher);
        let _ = fs::create_dir_all(&roots.game);
        std::env::set_var("HORIZON_LAUNCHER_HOME", &roots.launcher);
        std::env::set_var("HORIZON_HOME", &roots.game);
        if !env_set("HORIZON_LAUNCHER_NO_SELF_UPDATE") {
            std::env::set_var("HORIZON_LAUNCHER_NO_SELF_UPDATE", "1");
        }
        Some(roots.root)
    });
}

/// Returns the active portable root directory, if portable mode was activated at startup.
pub fn root() -> Option<&'static Path> {
    PORTABLE_ROOT.get().and_then(Option::as_deref)
}

/// Whether the launcher is currently running in portable mode.
pub fn is_active() -> bool {
    root().is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(label: &str) -> Self {
            let stamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let dir = std::env::temp_dir().join(format!(
                "horizon-portable-{label}-{}-{stamp}",
                std::process::id()
            ));
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn detects_portable_layout_next_to_exe() {
        let temp = TempDir::new("root");
        fs::create_dir_all(temp.0.join("launcher")).unwrap();
        fs::create_dir_all(temp.0.join("game")).unwrap();
        let exe = temp.0.join("horizon-launcher");

        let found = detect_from_exe(&exe).unwrap();
        assert_eq!(found.root, temp.0);
        assert_eq!(found.launcher, temp.0.join("launcher"));
        assert_eq!(found.game, temp.0.join("game"));
    }

    #[test]
    fn detects_portable_layout_from_bin_subfolder() {
        let temp = TempDir::new("bin");
        fs::create_dir_all(temp.0.join("bin")).unwrap();
        fs::create_dir_all(temp.0.join("launcher")).unwrap();
        fs::create_dir_all(temp.0.join("game")).unwrap();
        let exe = temp.0.join("bin").join("horizon-launcher");

        let found = detect_from_exe(&exe).unwrap();
        assert_eq!(found.root, temp.0);
        assert_eq!(found.launcher, temp.0.join("launcher"));
        assert_eq!(found.game, temp.0.join("game"));
    }

    #[test]
    fn detects_marker_file_without_existing_data_dirs() {
        let temp = TempDir::new("marker");
        fs::create_dir_all(temp.0.join("bin")).unwrap();
        fs::write(temp.0.join(".portable"), "").unwrap();
        let exe = temp.0.join("bin").join("horizon-launcher.exe");

        let found = detect_from_exe(&exe).unwrap();
        assert_eq!(found.root, temp.0);
        assert_eq!(found.launcher, temp.0.join("launcher"));
        assert_eq!(found.game, temp.0.join("game"));
    }

    #[test]
    fn ignores_non_bin_parent_and_partial_folders() {
        let temp = TempDir::new("ignore");
        // Missing `game/` directory and no `.portable` marker.
        fs::create_dir_all(temp.0.join("launcher")).unwrap();
        fs::create_dir_all(temp.0.join("release")).unwrap();
        assert_eq!(
            detect_from_exe(&temp.0.join("release/horizon-launcher")),
            None
        );

        // Even with both `launcher/` and `game/`, a non-`bin` subfolder does not match parent.
        fs::create_dir_all(temp.0.join("game")).unwrap();
        assert_eq!(
            detect_from_exe(&temp.0.join("release/horizon-launcher")),
            None
        );
    }

    #[test]
    fn prefers_exe_dir_over_bin_parent_when_both_are_portable() {
        let temp = TempDir::new("precedence");
        let bin = temp.0.join("bin");
        fs::create_dir_all(&bin).unwrap();
        fs::write(temp.0.join(".portable"), "").unwrap();
        fs::write(bin.join(".portable"), "").unwrap();

        let found = detect_from_exe(&bin.join("horizon-launcher")).unwrap();
        assert_eq!(found.root, bin);
    }

    #[test]
    fn init_respects_test_guard_and_stays_inactive() {
        init_from_env();
        assert!(!is_active());
        assert_eq!(root(), None);
    }
}
