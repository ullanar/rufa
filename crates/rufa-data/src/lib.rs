pub mod catalog;
pub mod checksum;
pub mod esi;
mod game;
pub mod icons;
pub mod price;
pub mod selfupdate;
pub mod update;

use std::path::{Path, PathBuf};

pub use catalog::{AttrLabel, Catalog, HullGroup, MarketNode, TypeRef};
pub use game::{Game, LoadError};

pub use esf_data::{Error, Info, InfoEsf, InfoName, InfoNameSde, Names, Sde, eve};

pub const SDE_FILE: &str = "sde.dat";
pub const NAMES_FILE: &str = "names.dat";
pub const TEXTS_FILE: &str = "texts.dat";

pub fn home_dir() -> PathBuf {
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home);
    }
    if let Some(profile) = std::env::var_os("USERPROFILE") {
        return PathBuf::from(profile);
    }
    if let (Some(drive), Some(path)) = (std::env::var_os("HOMEDRIVE"), std::env::var_os("HOMEPATH"))
    {
        let mut out = PathBuf::from(drive);
        out.push(path);
        return out;
    }
    PathBuf::from(".")
}

pub fn data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("RUFA_DATA_DIR") {
        return PathBuf::from(dir);
    }
    if cfg!(target_os = "windows") {
        if let Some(dir) = std::env::var_os("LOCALAPPDATA") {
            return PathBuf::from(dir).join("rufa");
        }
        return home_dir().join("AppData").join("Local").join("rufa");
    }
    if cfg!(target_os = "macos") {
        return home_dir()
            .join("Library")
            .join("Application Support")
            .join("rufa");
    }
    if let Some(dir) = std::env::var_os("XDG_DATA_HOME") {
        return PathBuf::from(dir).join("rufa");
    }
    home_dir().join(".local").join("share").join("rufa")
}

pub struct Bundle {
    pub sde: Sde,
    pub names: Option<Names>,
}

impl Bundle {
    pub fn open(dir: &Path) -> Result<Bundle, LoadError> {
        let bytes = std::fs::read(dir.join(SDE_FILE)).map_err(LoadError::Io)?;
        let sde = Sde::new(bytes).map_err(LoadError::Sde)?;
        let names = match std::fs::read(dir.join(NAMES_FILE)) {
            Ok(bytes) => Some(Names::new(bytes).map_err(LoadError::Sde)?),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(LoadError::Io(e)),
        };
        Ok(Bundle { sde, names })
    }
}

pub fn open_browser(url: &str) -> Result<(), String> {
    let mut command = if cfg!(target_os = "windows") {
        let mut c = std::process::Command::new("cmd");
        c.args(["/C", "start", "", url]);
        c
    } else if cfg!(target_os = "macos") {
        let mut c = std::process::Command::new("open");
        c.arg(url);
        c
    } else {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(url);
        c
    };
    command
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("cannot open a browser: {e}"))
}
