use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum OutputFormat {
    #[default]
    Webp,
    Jpeg,
    Png,
}

impl OutputFormat {
    pub fn extension(self) -> &'static str {
        match self {
            OutputFormat::Webp => "webp",
            OutputFormat::Jpeg => "jpg",
            OutputFormat::Png => "png",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ResizeMode {
    #[default]
    Px,
    Percent,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub format: OutputFormat,
    pub quality: u8,
    pub preserve_resolution: bool,
    pub resize_mode: ResizeMode,
    pub max_px: u32,
    pub scale_percent: u8,
    pub use_custom_dir: bool,
    pub custom_dir: Option<String>,
    pub strip_exif: bool,
    pub overwrite_existing: bool,
    pub always_on_top: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            format: OutputFormat::Webp,
            quality: 85,
            preserve_resolution: true,
            resize_mode: ResizeMode::Px,
            max_px: 1920,
            scale_percent: 75,
            use_custom_dir: false,
            custom_dir: None,
            strip_exif: true,
            overwrite_existing: false,
            always_on_top: false,
        }
    }
}

impl AppSettings {
    pub fn sanitize(mut self) -> Self {
        self.quality = self.quality.clamp(1, 100);
        self.max_px = self.max_px.clamp(16, 65535);
        self.scale_percent = self.scale_percent.clamp(5, 100);
        self.custom_dir = self
            .custom_dir
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        if self.custom_dir.is_none() {
            self.use_custom_dir = false;
        }
        self
    }

    pub fn active_custom_dir(&self) -> Option<&Path> {
        if self.use_custom_dir {
            self.custom_dir.as_deref().map(Path::new)
        } else {
            None
        }
    }
}

pub fn load_from_path(path: &Path) -> AppSettings {
    let Ok(raw) = fs::read_to_string(path) else {
        return AppSettings::default();
    };
    serde_json::from_str::<AppSettings>(&raw)
        .map(AppSettings::sanitize)
        .unwrap_or_default()
}

pub fn save_to_path(path: &Path, settings: &AppSettings) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Falha ao criar pasta de configuração: {e}"))?;
    }
    let sanitized = settings.clone().sanitize();
    let json = serde_json::to_string_pretty(&sanitized)
        .map_err(|e| format!("Falha ao serializar configurações: {e}"))?;

    let tmp_path = path.with_extension("json.tmp");
    fs::write(&tmp_path, json)
        .map_err(|e| format!("Falha ao gravar configurações temporárias: {e}"))?;
    fs::rename(&tmp_path, path)
        .map_err(|e| format!("Falha ao salvar settings.json: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn returns_defaults_when_file_missing_or_corrupt() {
        let dir = tempdir().unwrap();
        let missing = dir.path().join("settings.json");
        assert_eq!(load_from_path(&missing), AppSettings::default());

        fs::write(&missing, "{ not valid json").unwrap();
        assert_eq!(load_from_path(&missing), AppSettings::default());
    }

    #[test]
    fn saves_and_reloads_sanitized_settings() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("app-data").join("settings.json");
        let input = AppSettings {
            format: OutputFormat::Jpeg,
            quality: 140,
            preserve_resolution: false,
            resize_mode: ResizeMode::Percent,
            max_px: 4,
            scale_percent: 2,
            use_custom_dir: true,
            custom_dir: Some("  ".into()),
            strip_exif: false,
            overwrite_existing: true,
            always_on_top: true,
        };

        save_to_path(&file, &input).unwrap();
        let loaded = load_from_path(&file);
        assert_eq!(loaded.format, OutputFormat::Jpeg);
        assert_eq!(loaded.quality, 100);
        assert_eq!(loaded.max_px, 16);
        assert_eq!(loaded.scale_percent, 5);
        assert!(!loaded.use_custom_dir);
        assert_eq!(loaded.custom_dir, None);
        assert!(!loaded.strip_exif);
        assert!(loaded.overwrite_existing);
        assert!(loaded.always_on_top);
    }
}
