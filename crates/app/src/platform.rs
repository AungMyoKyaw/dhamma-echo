use std::path::{Path, PathBuf};

use dhamma_library_state::{MigrationSources, TAURI_IDENTIFIER};

pub fn native_data_dir() -> Result<PathBuf, String> {
    #[cfg(target_os = "macos")]
    {
        let home = std::env::var_os("HOME").ok_or_else(|| "HOME is unavailable".to_string())?;
        Ok(PathBuf::from(home).join("Library/Application Support/Dhamma Echo Native"))
    }
    #[cfg(target_os = "windows")]
    {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            return Ok(PathBuf::from(appdata).join("Dhamma Echo Native"));
        }
        let profile = std::env::var_os("USERPROFILE")
            .ok_or_else(|| "APPDATA and USERPROFILE are unavailable".to_string())?;
        Ok(PathBuf::from(profile).join("AppData/Roaming/Dhamma Echo Native"))
    }
    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    {
        if let Some(xdg) = std::env::var_os("XDG_DATA_HOME")
            && !xdg.is_empty()
        {
            return Ok(PathBuf::from(xdg).join("dhamma-echo-native"));
        }
        let home = std::env::var_os("HOME").ok_or_else(|| "HOME is unavailable".to_string())?;
        Ok(PathBuf::from(home).join(".local/share/dhamma-echo-native"))
    }
}

pub fn tauri_app_data_dir() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        Some(
            PathBuf::from(std::env::var_os("HOME")?)
                .join("Library/Application Support")
                .join(TAURI_IDENTIFIER),
        )
    }
    #[cfg(target_os = "windows")]
    {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            return Some(PathBuf::from(appdata).join(TAURI_IDENTIFIER));
        }
        Some(
            PathBuf::from(std::env::var_os("USERPROFILE")?)
                .join("AppData/Roaming")
                .join(TAURI_IDENTIFIER),
        )
    }
    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    {
        if let Some(xdg) = std::env::var_os("XDG_DATA_HOME")
            && !xdg.is_empty()
        {
            return Some(PathBuf::from(xdg).join(TAURI_IDENTIFIER));
        }
        Some(
            PathBuf::from(std::env::var_os("HOME")?)
                .join(".local/share")
                .join(TAURI_IDENTIFIER),
        )
    }
}

pub fn migration_sources() -> MigrationSources {
    MigrationSources {
        tauri_app_data_dir: tauri_app_data_dir(),
    }
}

pub fn locate_catalogue_db() -> Option<PathBuf> {
    if let Ok(explicit) = std::env::var("DHAMMA_ECHO_DB") {
        let p = PathBuf::from(explicit);
        if p.is_file() {
            return Some(p);
        }
    }
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        candidates.push(dir.join("../Resources/dhamma.db"));
        candidates.push(dir.join("resources/dhamma.db"));
        candidates.push(dir.join("../share/dhamma-echo/dhamma.db"));
        candidates.push(dir.join("dhamma.db"));
        candidates.push(dir.join("../../resources/dhamma.db"));
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("resources/dhamma.db"));
    }
    let manifest_db = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/dhamma.db");
    candidates.push(manifest_db);

    candidates.into_iter().find(|p| p.is_file())
}

pub fn primary_modifier_label() -> &'static str {
    if cfg!(target_os = "macos") {
        "⌘"
    } else {
        "Ctrl+"
    }
}
