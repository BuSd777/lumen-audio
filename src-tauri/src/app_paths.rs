//! Portable selection is lazy: a portable launch never asks Tauri for AppData.
use anyhow::{Context, Result, ensure};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug)]
pub struct AppPaths {
    pub data: PathBuf,
    pub portable: bool,
}
pub fn resolve(
    executable: &Path,
    portable_env: Option<&str>,
    override_dir: Option<PathBuf>,
    installed: impl FnOnce() -> Result<PathBuf>,
) -> Result<AppPaths> {
    let parent = executable.parent().context("Executable has no directory")?;
    let portable = portable_env
        .is_some_and(|s| matches!(s.to_lowercase().as_str(), "1" | "true" | "yes"))
        || parent.join("portable.flag").is_file()
        || parent.join("data").is_dir()
        || executable
            .file_stem()
            .is_some_and(|s| s.to_string_lossy().to_lowercase().contains("portable"));
    let data = if portable {
        parent.join("data")
    } else if let Some(path) = override_dir {
        path
    } else {
        installed()?
    };
    ensure!(data.is_absolute(), "Data directory must be absolute");
    fs::create_dir_all(&data)
        .with_context(|| format!("Cannot create data directory: {}", data.display()))?;
    // Fail visibly on a read-only USB drive; never silently fall back to AppData.
    let probe = data.join(format!(".write-test-{}", std::process::id()));
    fs::write(&probe, b"").context("Data directory is not writable")?;
    fs::remove_file(probe)?;
    Ok(AppPaths { data, portable })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn markers_name_env_and_override_never_touch_appdata() {
        for trigger in ["flag", "folder", "name", "env"] {
            let root = tempfile::tempdir().unwrap();
            let exe = root.path().join(if trigger == "name" {
                "Lumen-Portable.exe"
            } else {
                "lumen.exe"
            });
            if trigger == "flag" {
                fs::write(root.path().join("portable.flag"), "").unwrap();
            }
            if trigger == "folder" {
                fs::create_dir(root.path().join("data")).unwrap();
            }
            let paths = resolve(
                &exe,
                (trigger == "env").then_some("true"),
                Some(root.path().join("ignored")),
                || panic!("AppData was accessed"),
            )
            .unwrap();
            assert!(paths.portable);
            assert_eq!(paths.data, root.path().join("data"));
            assert!(!root.path().join("ignored").exists());
        }
    }
    #[test]
    fn installed_and_explicit_data_are_supported() {
        let root = tempfile::tempdir().unwrap();
        let exe = root.path().join("app/lumen.exe");
        let custom = root.path().join("custom");
        assert_eq!(
            resolve(&exe, Some("0"), Some(custom.clone()), || panic!())
                .unwrap()
                .data,
            custom
        );
        let installed = root.path().join("installed");
        assert!(
            !resolve(&exe, None, None, || Ok(installed))
                .unwrap()
                .portable
        );
    }
}
