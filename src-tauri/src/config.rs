//! Réglages du récepteur, sauvegardés en JSON, et traduction en arguments UxPlay.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Config {
    pub name: String,
    pub resolution: String,
    pub fps: u32,
    pub fullscreen: bool,
    pub audio: bool,
    pub h265: bool,
    /// `-vsync no` : affiche chaque image dès son arrivée.
    pub low_latency: bool,
    pub video_sink: String,
    pub autostart: bool,
    /// Code à l'écran pour tout iPhone pas encore enregistré.
    pub pin: bool,
    /// Vide = recherche automatique.
    pub uxplay_path: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            name: "Mon PC".into(),
            resolution: "1920x1080".into(),
            fps: 60,
            fullscreen: false,
            audio: true,
            h265: true,
            low_latency: true,
            video_sink: "d3d12videosink".into(),
            autostart: true,
            pin: true,
            uxplay_path: String::new(),
        }
    }
}

const RESOLUTIONS: [&str; 4] = ["1280x720", "1920x1080", "2560x1440", "3840x2160"];
const SINKS: [&str; 3] = ["d3d12videosink", "d3d11videosink", "autovideosink"];

impl Config {
    pub fn validate(&self) -> Result<(), String> {
        let name = self.name.trim();
        if name.is_empty() || name.chars().count() > 50 {
            return Err("Le nom doit faire entre 1 et 50 caractères.".into());
        }
        if name.starts_with('-') || name.chars().any(char::is_control) {
            return Err("Le nom ne peut pas commencer par « - » ni contenir de retour à la ligne.".into());
        }
        if !RESOLUTIONS.contains(&self.resolution.as_str()) {
            return Err("Résolution non prise en charge.".into());
        }
        if !(1..=120).contains(&self.fps) {
            return Err("Les FPS doivent être entre 1 et 120.".into());
        }
        if !SINKS.contains(&self.video_sink.as_str()) {
            return Err("Sortie vidéo non prise en charge.".into());
        }
        Ok(())
    }

    pub fn uxplay_args(&self) -> Vec<String> {
        let mut args: Vec<String> = vec![
            "-n".into(),
            self.name.trim().into(),
            "-nh".into(), // pas de « @NOM-DU-PC » après le nom
            "-s".into(),
            format!("{}@{}", self.resolution, self.fps),
            "-fps".into(),
            self.fps.to_string(),
            "-p".into(), // ports fixes : TCP 7000,7001,7100, UDP 6000,6001,7011
            "-nohold".into(), // un nouvel appareil remplace l'ancien
            "-vs".into(),
            self.video_sink.clone(),
        ];
        if self.low_latency {
            args.extend(["-vsync".into(), "no".into()]);
        }
        if self.fullscreen {
            args.push("-fs".into());
        }
        if self.h265 {
            args.push("-h265".into());
        }
        if !self.audio {
            args.extend(["-as".into(), "0".into()]);
        }
        args
    }

    /// Code d'accès : les iPhone acceptés sont mémorisés dans `dir`.
    /// « -reg » doit suivre « -pin », sinon UxPlay le lirait comme le code.
    pub fn pin_args(&self, dir: &Path) -> Vec<String> {
        if !self.pin {
            return Vec::new();
        }
        let file = |name: &str| dir.join(name).display().to_string();
        vec!["-pin".into(), "-reg".into(), file("iphones.register"), "-key".into(), file("uxplay.pem")]
    }

    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str::<Self>(&s).ok())
            .filter(|c| c.validate().is_ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(path, json).map_err(|e| e.to_string())
    }

    /// Chemin réglé à la main, sinon `uxplay\bin` à côté de l'application, sinon MSYS2.
    pub fn find_uxplay(&self) -> Option<PathBuf> {
        let manual = self.uxplay_path.trim().trim_matches('"');
        if !manual.is_empty() {
            // Uniquement UxPlay : ce réglage ne doit pas pouvoir lancer un autre programme.
            let named_uxplay = |p: &PathBuf| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("uxplay.exe"));
            return Some(PathBuf::from(manual)).filter(|p| named_uxplay(p) && p.is_file());
        }
        let bundled = std::env::current_exe()
            .ok()
            .and_then(|exe| Some(exe.parent()?.join("uxplay").join("bin").join("uxplay.exe")));
        // C:\msys64 est modifiable par tous les comptes du PC : en développement seulement.
        let msys: &[&str] = if cfg!(debug_assertions) {
            &[r"C:\msys64\ucrt64\bin\uxplay.exe", r"C:\msys64\mingw64\bin\uxplay.exe"]
        } else {
            &[]
        };
        bundled
            .into_iter()
            .chain(msys.iter().map(PathBuf::from))
            .find(|p| p.is_file())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_args_target_sharp_low_latency_60fps() {
        let c = Config::default();
        c.validate().unwrap();
        let line = c.uxplay_args().join(" ");
        assert!(line.contains("-s 1920x1080@60 -fps 60") && line.contains("-h265"));
        assert!(line.contains("-vsync no"));
        assert!(!line.contains("-fs") && !line.contains("-as 0"));
    }

    #[test]
    fn options_add_their_flags() {
        let c = Config { fullscreen: true, audio: false, h265: true, ..Config::default() };
        let line = c.uxplay_args().join(" ");
        assert!(line.contains("-fs") && line.contains("-h265") && line.contains("-as 0"));
    }

    #[test]
    fn a_pin_is_asked_by_default_and_never_fixed() {
        let args = Config::default().pin_args(Path::new("d"));
        assert_eq!(&args[..2], ["-pin", "-reg"]);
        assert!(Config { pin: false, ..Config::default() }.pin_args(Path::new("d")).is_empty());
        // Un réglage enregistré avant cette option reste protégé.
        assert!(serde_json::from_str::<Config>("{}").unwrap().pin);
    }

    #[test]
    fn rejects_names_that_look_like_options() {
        let c = Config { name: "-reset".into(), ..Config::default() };
        assert!(c.validate().is_err());
    }
}
