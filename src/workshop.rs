//! Discovery and parsing of Wallpaper Engine Steam Workshop content.
//!
//! Wallpaper Engine's Steam app id is 431960, so subscribed Workshop items live
//! under `<steam library>/steamapps/workshop/content/431960/<item id>/`.
//! Each item has a `project.json` describing its type and main file.

use anyhow::{bail, Context, Result};
use serde::Deserialize;
use std::fs;
use std::path::{Path, PathBuf};

pub const WALLPAPER_ENGINE_APPID: &str = "431960";

#[derive(Debug, Clone)]
pub struct Wallpaper {
    /// Workshop folder id (also the Steam Workshop item id).
    pub id: String,
    pub title: String,
    pub kind: WallpaperKind,
    /// Absolute path to the main asset (e.g. video.mp4 or index.html).
    pub file: PathBuf,
    /// Absolute path to the preview image, if present.
    pub preview: Option<PathBuf>,
    #[allow(dead_code)]
    pub folder: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WallpaperKind {
    Video,
    Web,
    Scene,
    Application,
    Unknown,
}

impl WallpaperKind {
    fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "video" => Self::Video,
            "web" => Self::Web,
            "scene" => Self::Scene,
            "application" => Self::Application,
            _ => Self::Unknown,
        }
    }

    /// Only video and web wallpapers are renderable in this build.
    pub fn supported(self) -> bool {
        matches!(self, Self::Video | Self::Web)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Video => "video",
            Self::Web => "web",
            Self::Scene => "scene",
            Self::Application => "application",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Deserialize)]
struct ProjectJson {
    #[serde(default)]
    title: Option<String>,
    #[serde(default, rename = "type")]
    kind: Option<String>,
    #[serde(default)]
    file: Option<String>,
    #[serde(default)]
    preview: Option<String>,
}

/// Locate the `.../workshop/content/431960` directory, or use the override.
pub fn find_workshop_dir(override_dir: Option<PathBuf>) -> Result<PathBuf> {
    if let Some(d) = override_dir {
        if !d.is_dir() {
            bail!("--dir path does not exist: {}", d.display());
        }
        return Ok(d);
    }

    let steam = steam_path().context(
        "Could not find your Steam install automatically. \
         Pass the folder explicitly with:  rustpaper --dir \"<...>\\workshop\\content\\431960\"",
    )?;

    // Primary library first, then any extra libraries from libraryfolders.vdf.
    let mut libraries = vec![steam.join("steamapps")];
    let vdf = steam.join("steamapps").join("libraryfolders.vdf");
    if let Ok(txt) = fs::read_to_string(&vdf) {
        for lib in parse_library_paths(&txt) {
            libraries.push(Path::new(&lib).join("steamapps"));
        }
    }

    for lib in libraries {
        let candidate = lib
            .join("workshop")
            .join("content")
            .join(WALLPAPER_ENGINE_APPID);
        if candidate.is_dir() {
            return Ok(candidate);
        }
    }

    bail!(
        "No Wallpaper Engine Workshop folder found. \
         Make sure you've subscribed to wallpapers, or pass --dir \"<...>\\431960\""
    )
}

#[cfg(windows)]
fn steam_path() -> Result<PathBuf> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let key = hkcu
        .open_subkey(r"Software\Valve\Steam")
        .context("Steam registry key not found")?;
    let path: String = key.get_value("SteamPath").context("SteamPath value missing")?;
    Ok(PathBuf::from(path))
}

#[cfg(not(windows))]
fn steam_path() -> Result<PathBuf> {
    bail!("Steam auto-detection is only implemented on Windows")
}

/// Very small, tolerant parser for the `"path"  "<value>"` lines in
/// libraryfolders.vdf (we don't need a full VDF parser for this).
fn parse_library_paths(vdf: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in vdf.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("\"path\"") {
            if let Some(open) = rest.find('"') {
                let after = &rest[open + 1..];
                if let Some(close) = after.find('"') {
                    // VDF escapes backslashes as \\
                    out.push(after[..close].replace("\\\\", "\\"));
                }
            }
        }
    }
    out
}

/// Scan the workshop directory and return every item with a valid project.json.
pub fn load_wallpapers(dir: &Path) -> Result<Vec<Wallpaper>> {
    let mut list = Vec::new();

    for entry in
        fs::read_dir(dir).with_context(|| format!("reading workshop folder {}", dir.display()))?
    {
        let folder = match entry {
            Ok(e) => e.path(),
            Err(_) => continue,
        };
        if !folder.is_dir() {
            continue;
        }

        let proj = folder.join("project.json");
        let txt = match fs::read_to_string(&proj) {
            Ok(t) => t,
            Err(_) => continue, // not a wallpaper item
        };
        let pj: ProjectJson = match serde_json::from_str(&txt) {
            Ok(p) => p,
            Err(_) => continue, // malformed; skip rather than fail the whole scan
        };

        let id = folder
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();

        let kind = pj
            .kind
            .as_deref()
            .map(WallpaperKind::parse)
            .unwrap_or(WallpaperKind::Unknown);

        let file = pj
            .file
            .map(|f| folder.join(f))
            .unwrap_or_else(|| folder.clone());

        let preview = pj
            .preview
            .map(|p| folder.join(p))
            .filter(|p| p.exists());

        let title = pj.title.filter(|t| !t.is_empty()).unwrap_or_else(|| id.clone());

        list.push(Wallpaper {
            id,
            title,
            kind,
            file,
            preview,
            folder,
        });
    }

    list.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
    Ok(list)
}
