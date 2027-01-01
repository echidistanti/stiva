//! What the program remembers between runs, and where the encoded file goes.

use crate::look::{Accent, Mode};
use crate::model::EncodeSettings;
use crate::probe::{AudioTrack, SubTrack};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum DestMode {
    /// One folder for everything: the chosen one, or Videos\Stiva.
    #[default]
    Folder,
    NextToSource,
}

/// What to do when the file to write is already there.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum OnExists {
    #[default]
    Rename,
    Overwrite,
    Skip,
    Ask,
}

impl OnExists {
    pub const ALL: [OnExists; 4] = [OnExists::Rename, OnExists::Overwrite, OnExists::Skip, OnExists::Ask];

    pub fn label(self) -> &'static str {
        match self {
            OnExists::Rename => "Add a number to the name",
            OnExists::Overwrite => "Overwrite it",
            OnExists::Skip => "Skip the file",
            OnExists::Ask => "Ask me",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct WindowGeom {
    /// From the corner of the main screen, wherever the window is.
    pub pos: Option<[f32; 2]>,
    pub size: [f32; 2],
    pub maximized: bool,
}

/// Which tracks to keep in every file: the languages, as the files write them ("ita, eng"), and two switches. With no
/// language and the switches off every track is kept, as before there were rules.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct TrackRules {
    pub audio_langs: String,
    pub sub_langs: String,
    /// Leave out the audio tracks whose title says they are a commentary.
    pub no_commentary: bool,
    /// Keep only the subtitles marked as forced.
    pub forced_only: bool,
}

/// The codes in a list typed by hand: split at commas and spaces, in lower case.
fn codes(list: &str) -> Vec<String> {
    list.split([',', ' ', ';']).map(|c| c.trim().to_lowercase()).filter(|c| !c.is_empty()).collect()
}

fn wanted(langs: &[String], lang: &str) -> bool {
    langs.is_empty() || langs.iter().any(|l| l.eq_ignore_ascii_case(lang))
}

impl TrackRules {
    /// The audio tracks to keep, as places in `tracks`, and whether none matched. A file that has sound keeps at least
    /// one track, or it could not be encoded: then the default one, or the first.
    pub fn audio(&self, tracks: &[AudioTrack]) -> (Vec<usize>, bool) {
        let langs = codes(&self.audio_langs);
        let commentary = |t: &AudioTrack| {
            let title = t.title.to_lowercase();
            title.contains("commentary") || title.contains("commento")
        };
        let keep: Vec<usize> = tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| wanted(&langs, &t.lang) && !(self.no_commentary && commentary(t)))
            .map(|(i, _)| i)
            .collect();
        if !keep.is_empty() || tracks.is_empty() {
            return (keep, false);
        }
        (vec![tracks.iter().position(|t| t.default).unwrap_or(0)], true)
    }

    /// The subtitles to keep, and whether the rules asked for some the file does not have. None is a fine answer.
    pub fn subs(&self, tracks: &[SubTrack]) -> (Vec<usize>, bool) {
        let langs = codes(&self.sub_langs);
        let keep: Vec<usize> =
            tracks.iter().enumerate().filter(|(_, t)| wanted(&langs, &t.lang) && (!self.forced_only || t.forced)).map(|(i, _)| i).collect();
        let asked = !langs.is_empty() || self.forced_only;
        let missed = asked && keep.is_empty() && !tracks.is_empty();
        (keep, missed)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Settings {
    pub dest_mode: DestMode,
    pub dest_dir: Option<PathBuf>,
    pub on_exists: OnExists,
    /// Folder holding ffmpeg and ffprobe, when the user does not want the downloaded ones.
    pub ffmpeg_dir: Option<PathBuf>,
    pub encode: EncodeSettings,
    /// The preset the settings started from, by name; the window says "Modified" when they have moved away from it.
    pub preset: Option<String>,
    pub window: Option<WindowGeom>,
    /// How large the text is: 1.0 is the normal size, changed with Ctrl+plus and Ctrl+minus.
    pub zoom: Option<f32>,
    /// Light, dark or as the system, and the accent colour.
    pub mode: Mode,
    pub accent: Accent,
    /// The Customize section of the window is open.
    pub customize: bool,
    /// Which audio and subtitle tracks every file keeps, whatever the preset.
    pub tracks: TrackRules,
    /// There was no settings file: this is the first start, and the window begins from a preset.
    #[serde(skip)]
    pub fresh: bool,
}

fn file() -> PathBuf {
    crate::deps::data_dir().join("settings.json")
}

impl Settings {
    pub fn load() -> Settings {
        std::fs::read_to_string(file())
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_else(|| Settings { fresh: true, ..Default::default() })
    }

    pub fn save(&self) {
        let path = file();
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let Ok(json) = serde_json::to_string_pretty(self) else {
            return;
        };
        let part = path.with_extension("json.part");
        if std::fs::write(&part, json).is_ok() {
            let _ = std::fs::rename(&part, &path);
        }
    }

    /// The folder used when files go to one place.
    pub fn out_dir(&self) -> PathBuf {
        self.dest_dir
            .clone()
            .or_else(|| dirs::video_dir().map(|d| d.join("Stiva")))
            .or_else(|| dirs::home_dir().map(|d| d.join("Stiva")))
            .unwrap_or_else(|| PathBuf::from("Stiva"))
    }

    /// Where the file for `src` would be written, before any check about existing files.
    pub fn output_path(&self, src: &Path) -> PathBuf {
        self.output_path_for(src, self.encode.container)
    }

    /// The same, for a job that was set up with another container than the one now in the window.
    pub fn output_path_for(&self, src: &Path, container: crate::model::Container) -> PathBuf {
        let dir = match self.dest_mode {
            DestMode::NextToSource => src.parent().map(Path::to_path_buf).unwrap_or_else(|| self.out_dir()),
            DestMode::Folder => self.out_dir(),
        };
        let stem = src.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "video".into());
        dir.join(format!("{stem}.{}", container.ext()))
    }
}

#[derive(Debug, PartialEq)]
pub enum Resolution {
    Use(PathBuf),
    /// The file is there and the user wants to be asked.
    Ask(PathBuf),
    Skip,
}

fn same_file(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| {
        let p = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        let s = p.to_string_lossy().into_owned();
        if cfg!(windows) { s.to_lowercase() } else { s }
    };
    norm(a) == norm(b)
}

/// "name.mp4" -> "name (1).mp4", "name (2).mp4", ... the first one that is free.
pub fn unique(path: &Path) -> PathBuf {
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let ext = path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
    (1..).map(|n| dir.join(format!("{stem} ({n}){ext}"))).find(|p| !p.exists()).expect("an endless range always ends")
}

/// The path itself when it is free, otherwise the first free numbered one.
pub fn unique_with(path: &Path) -> PathBuf {
    if path.exists() { unique(path) } else { path.to_path_buf() }
}

/// Applies the choice about existing files. The source file is never the target: when the output
/// would land on the file being read (next to the source, same extension), it gets a number instead,
/// whatever the choice is.
pub fn resolve(policy: OnExists, desired: PathBuf, src: &Path) -> Resolution {
    if same_file(&desired, src) {
        return Resolution::Use(unique(&desired));
    }
    if !desired.exists() {
        return Resolution::Use(desired);
    }
    match policy {
        OnExists::Rename => Resolution::Use(unique(&desired)),
        OnExists::Overwrite => Resolution::Use(desired),
        OnExists::Skip => Resolution::Skip,
        OnExists::Ask => Resolution::Ask(desired),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Container;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("stiva-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn the_name_follows_the_source_and_the_container() {
        let mut s = Settings { dest_dir: Some(PathBuf::from("/out")), ..Default::default() };
        assert_eq!(s.output_path(Path::new("/in/Film.avi")), PathBuf::from("/out/Film.mp4"));
        s.encode.container = Container::Mkv;
        s.dest_mode = DestMode::NextToSource;
        assert_eq!(s.output_path(Path::new("/in/Film.avi")), PathBuf::from("/in/Film.mkv"));
    }

    #[test]
    fn existing_files_follow_the_choice() {
        let d = scratch("exists");
        let src = d.join("src.avi");
        let out = d.join("a.mp4");
        std::fs::write(&out, b"x").unwrap();
        assert_eq!(resolve(OnExists::Rename, out.clone(), &src), Resolution::Use(d.join("a (1).mp4")));
        std::fs::write(d.join("a (1).mp4"), b"x").unwrap();
        assert_eq!(resolve(OnExists::Rename, out.clone(), &src), Resolution::Use(d.join("a (2).mp4")));
        assert_eq!(resolve(OnExists::Overwrite, out.clone(), &src), Resolution::Use(out.clone()));
        assert_eq!(resolve(OnExists::Skip, out.clone(), &src), Resolution::Skip);
        assert_eq!(resolve(OnExists::Ask, out.clone(), &src), Resolution::Ask(out.clone()));
        assert_eq!(resolve(OnExists::Skip, d.join("free.mp4"), &src), Resolution::Use(d.join("free.mp4")));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_source_is_never_overwritten() {
        let d = scratch("source");
        let src = d.join("movie.mp4");
        std::fs::write(&src, b"original").unwrap();
        for policy in OnExists::ALL {
            match resolve(policy, src.clone(), &src) {
                Resolution::Use(p) => assert_eq!(p, d.join("movie (1).mp4"), "{policy:?}"),
                other => panic!("{policy:?} gave {other:?}"),
            }
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_track_rules_keep_the_languages_asked_and_always_one_audio_track() {
        let a =
            |lang: &str, title: &str, default: bool| AudioTrack { lang: lang.into(), title: title.into(), default, ..Default::default() };
        let audio = [a("eng", "", false), a("ita", "", true), a("ita", "Commento del regista", false), a("und", "", false)];
        let mut r = TrackRules::default();
        // No rules: everything, as before.
        assert_eq!(r.audio(&audio), (vec![0, 1, 2, 3], false));
        r.audio_langs = "ITA, jpn".into();
        assert_eq!(r.audio(&audio), (vec![1, 2], false));
        r.no_commentary = true;
        assert_eq!(r.audio(&audio), (vec![1], false));
        // No Japanese at all: the default track stays, or the file could not be encoded.
        r.audio_langs = "jpn".into();
        assert_eq!(r.audio(&audio), (vec![1], true));
        let untagged = [a("", "", false), a("", "", false)];
        assert_eq!(r.audio(&untagged), (vec![0], true));
        assert_eq!(r.audio(&[]), (vec![], false));
    }

    #[test]
    fn the_track_rules_pick_subtitles_by_language_and_forced() {
        let t = |lang: &str, forced: bool| SubTrack { lang: lang.into(), forced, ..Default::default() };
        let subs = [t("ita", false), t("ita", true), t("eng", false), t("", true)];
        let mut r = TrackRules::default();
        assert_eq!(r.subs(&subs), (vec![0, 1, 2, 3], false));
        r.sub_langs = "ita".into();
        assert_eq!(r.subs(&subs), (vec![0, 1], false));
        r.forced_only = true;
        assert_eq!(r.subs(&subs), (vec![1], false));
        // Forced only, any language.
        r.sub_langs.clear();
        assert_eq!(r.subs(&subs), (vec![1, 3], false));
        // None in the language asked: no subtitles, and the file is counted.
        r.sub_langs = "fre".into();
        assert_eq!(r.subs(&subs), (vec![], true));
        // A file with no subtitles misses nothing.
        assert_eq!(r.subs(&[]), (vec![], false));
    }

    #[test]
    fn old_and_partial_settings_files_still_load() {
        let s: Settings = serde_json::from_str(r#"{"on_exists":"Skip"}"#).unwrap();
        assert_eq!(s.on_exists, OnExists::Skip);
        assert_eq!(s.dest_mode, DestMode::Folder);
        assert!(s.window.is_none());
        assert_eq!((s.mode, s.accent), (Mode::System, Accent::Magenta));
    }
}
