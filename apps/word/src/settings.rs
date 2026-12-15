//! The add-in's settings: the rule set and the page size, kept in %APPDATA%\ThaiBrailleStudio\word.txt
//! (lines "key=value").

use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub set: String,
    pub width: usize,
    pub lines: usize,
}

impl Default for Settings {
    fn default() -> Self { Settings { set: tbs::builtin::CHOICES[0].to_string(), width: 40, lines: 25 } }
}

fn path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("ThaiBrailleStudio").join("word.txt"))
}

impl Settings {
    pub fn load() -> Settings {
        let mut s = Settings::default();
        let Some(text) = path().and_then(|p| std::fs::read_to_string(p).ok()) else { return s };
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            match k.trim() {
                "set" if tbs::builtin::CHOICES.contains(&v.trim()) => s.set = v.trim().to_string(),
                "width" => if let Ok(n) = v.trim().parse::<usize>() { s.width = n.clamp(10, 100) },
                "lines" => if let Ok(n) = v.trim().parse::<usize>() { s.lines = n.clamp(3, 60) },
                _ => {}
            }
        }
        s
    }

    pub fn save(&self) {
        let Some(p) = path() else { return };
        if let Some(dir) = p.parent() { let _ = std::fs::create_dir_all(dir); }
        let _ = std::fs::write(p, format!("set={}\nwidth={}\nlines={}\n", self.set, self.width, self.lines));
    }
}
