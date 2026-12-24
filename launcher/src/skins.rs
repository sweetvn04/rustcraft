//! Local skins and capes for offline player names (`skins/<name>.png`, `skins/<name>.cape.png`),
//! passed to the game via `HORIZON_OFFLINE_SKIN`, `HORIZON_OFFLINE_SKIN_MODEL`, and
//! `HORIZON_OFFLINE_CAPE`.

use image::ImageFormat;
use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

const MAX_TEXTURE_BYTES: u64 = 4 << 20;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SkinModel {
    #[default]
    Classic,
    Slim,
}

impl SkinModel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Classic => "classic",
            Self::Slim => "slim",
        }
    }

    pub fn toggled(self) -> Self {
        match self {
            Self::Classic => Self::Slim,
            Self::Slim => Self::Classic,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct OfflineLook {
    #[serde(default)]
    pub model: SkinModel,
}

pub fn key(name: &str) -> String {
    name.trim().to_ascii_lowercase()
}

pub fn skins_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("skins")
}

pub fn skin_path(data_dir: &Path, name: &str) -> PathBuf {
    skins_dir(data_dir).join(format!("{}.png", key(name)))
}

pub fn cape_path(data_dir: &Path, name: &str) -> PathBuf {
    skins_dir(data_dir).join(format!("{}.cape.png", key(name)))
}

pub fn has_skin(data_dir: &Path, name: &str) -> bool {
    skin_path(data_dir, name).is_file()
}

pub fn has_cape(data_dir: &Path, name: &str) -> bool {
    cape_path(data_dir, name).is_file()
}

fn read_capped(src: &Path) -> Result<Vec<u8>, String> {
    let file = fs::File::open(src).map_err(|e| format!("{}: {e}", src.display()))?;
    if file.metadata().map_err(|e| e.to_string())?.len() > MAX_TEXTURE_BYTES {
        return Err("PNG file is too large (max 4 MB).".into());
    }
    let mut bytes = Vec::new();
    file.take(MAX_TEXTURE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_TEXTURE_BYTES {
        return Err("PNG file is too large (max 4 MB).".into());
    }
    Ok(bytes)
}

fn write_atomic(target: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(dir) = target.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let tmp = target.with_extension(format!("png.{}.tmp", std::process::id()));
    if let Err(e) = fs::write(&tmp, bytes).and_then(|()| fs::rename(&tmp, target)) {
        let _ = fs::remove_file(&tmp);
        return Err(e.to_string());
    }
    Ok(())
}

/// Validates and stores a 64x64 or 64x32 PNG skin for offline player `name`.
pub fn set_skin(data_dir: &Path, name: &str, src: &Path) -> Result<PathBuf, String> {
    let bytes = read_capped(src)?;
    let (w, h) = image::ImageReader::with_format(Cursor::new(&bytes), ImageFormat::Png)
        .into_dimensions()
        .map_err(|_| "Skin must be a valid PNG file.".to_string())?;
    if !matches!((w, h), (64, 32 | 64)) || crate::heads::face(&bytes).is_none() {
        return Err("Skin must be a 64×64 or 64×32 PNG file.".into());
    }
    let target = skin_path(data_dir, name);
    write_atomic(&target, &bytes)?;
    Ok(target)
}

/// Validates and stores a PNG cape for offline player `name`.
pub fn set_cape(data_dir: &Path, name: &str, src: &Path) -> Result<PathBuf, String> {
    let bytes = read_capped(src)?;
    let (w, h) = image::ImageReader::with_format(Cursor::new(&bytes), ImageFormat::Png)
        .into_dimensions()
        .map_err(|_| "Cape must be a valid PNG file.".to_string())?;
    if w == 0 || h == 0 || w > 2048 || h > 2048 {
        return Err("Cape PNG dimensions must be between 1×1 and 2048×2048.".into());
    }
    image::load_from_memory_with_format(&bytes, ImageFormat::Png)
        .map_err(|_| "Cape must be a valid PNG file.".to_string())?;
    let target = cape_path(data_dir, name);
    write_atomic(&target, &bytes)?;
    Ok(target)
}

pub fn clear_skin(data_dir: &Path, name: &str) -> Result<(), String> {
    remove_file_if_exists(&skin_path(data_dir, name))
}

pub fn clear_cape(data_dir: &Path, name: &str) -> Result<(), String> {
    remove_file_if_exists(&cape_path(data_dir, name))
}

pub fn remove_all(data_dir: &Path, name: &str) {
    let _ = clear_skin(data_dir, name);
    let _ = clear_cape(data_dir, name);
}

fn remove_file_if_exists(path: &Path) -> Result<(), String> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

/// Environment variables read by `horizon-client-render` (`offline_skin`, `offline_cape`).
pub fn offline_env(data_dir: &Path, name: &str, model: SkinModel) -> Vec<(&'static str, String)> {
    let mut env = Vec::new();
    let skin = skin_path(data_dir, name);
    if skin.is_file() {
        env.push(("HORIZON_OFFLINE_SKIN", skin.to_string_lossy().into_owned()));
        env.push(("HORIZON_OFFLINE_SKIN_MODEL", model.as_str().into()));
    }
    let cape = cape_path(data_dir, name);
    if cape.is_file() {
        env.push(("HORIZON_OFFLINE_CAPE", cape.to_string_lossy().into_owned()));
    }
    env
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgba};

    fn png_bytes(w: u32, h: u32) -> Vec<u8> {
        let img = ImageBuffer::from_pixel(w, h, Rgba([10u8, 20, 30, 255]));
        let mut out = Vec::new();
        img.write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
            .unwrap();
        out
    }

    #[test]
    fn validates_and_emits_offline_skin_and_cape_env() {
        let dir = std::env::temp_dir().join(format!("horizon-skins-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let bad = dir.join("bad.png");
        fs::write(&bad, png_bytes(32, 32)).unwrap();
        assert!(set_skin(&dir, "SweetVN", &bad).is_err());

        let good_skin = dir.join("skin.png");
        fs::write(&good_skin, png_bytes(64, 64)).unwrap();
        let stored_skin = set_skin(&dir, "SweetVN", &good_skin).unwrap();
        assert!(stored_skin.ends_with("skins/sweetvn.png"));

        let good_cape = dir.join("cape.png");
        fs::write(&good_cape, png_bytes(64, 32)).unwrap();
        let stored_cape = set_cape(&dir, "SweetVN", &good_cape).unwrap();
        assert!(stored_cape.ends_with("skins/sweetvn.cape.png"));

        let env = offline_env(&dir, "SweetVN", SkinModel::Slim);
        assert_eq!(
            env,
            vec![
                (
                    "HORIZON_OFFLINE_SKIN",
                    stored_skin.to_string_lossy().into_owned()
                ),
                ("HORIZON_OFFLINE_SKIN_MODEL", "slim".into()),
                (
                    "HORIZON_OFFLINE_CAPE",
                    stored_cape.to_string_lossy().into_owned()
                ),
            ]
        );

        remove_all(&dir, "SweetVN");
        assert!(offline_env(&dir, "SweetVN", SkinModel::Classic).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }
}
