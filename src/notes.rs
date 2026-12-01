//! "Save README and release info": a folder named after the project, with a copy of its README and a
//! small text file about the latest release. Nothing else is downloaded. Pure logic and file writing,
//! the README comes through the `Net` trait like everything else.

use crate::*;
use std::path::{Path, PathBuf};

/// A name that Windows accepts as a folder name: no forbidden characters, no trailing dot or space,
/// not a reserved device name, not too long.
pub fn folder_name(name: &str) -> String {
    let mut s: String = name.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { ' ' } else { c }).collect();
    s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    s = s.trim_matches(|c| c == '.' || c == ' ').chars().take(80).collect::<String>();
    s = s.trim_end_matches(['.', ' ']).to_string();
    let stem = s.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.as_bytes()[3].is_ascii_digit());
    if s.is_empty() || reserved {
        s.insert_str(0, "project ");
        s = s.trim().to_string();
    }
    s
}

/// The text of RELEASE.txt.
pub fn release_text(p: &Project, name: &str) -> String {
    let mut out = format!("{}\r\n{}\r\n\r\n", name, "=".repeat(name.chars().count().max(3)));
    match &p.latest {
        Some(l) => {
            out.push_str(&format!("Latest release: {}\r\n", if l.name.is_empty() || l.name == l.tag { l.tag.clone() } else { format!("{} ({})", l.name, l.tag) }));
            if !l.published_at.is_empty() {
                out.push_str(&format!("Published: {}\r\n", l.published_at.chars().take(10).collect::<String>()));
            }
            if !l.url.is_empty() {
                out.push_str(&format!("Download page: {}\r\n", l.url));
            }
        }
        None => out.push_str("No release found yet.\r\n"),
    }
    out.push_str(&format!("Repository: {}\r\n", p.html_url));
    out
}

/// What was saved for one project.
#[derive(Debug, Clone, PartialEq)]
pub struct Saved {
    pub folder: PathBuf,
    pub readme: bool,
}

/// Write `<dir>/<name>/README.md` (GitHub projects, when they have one) and `RELEASE.txt`.
pub fn save_notes(net: &dyn Net, dir: &Path, p: &Project, token: &str) -> Result<Saved, String> {
    let name = display_name(p);
    let folder = dir.join(folder_name(&name));
    std::fs::create_dir_all(&folder).map_err(|e| format!("{}: {}", folder.display(), e))?;
    let mut readme = false;
    if p.host.is_none() {
        if let Some(bytes) = fetch_readme_bytes(net, &p.owner, &p.repo, token) {
            std::fs::write(folder.join("README.md"), bytes).map_err(|e| e.to_string())?;
            readme = true;
        }
    }
    std::fs::write(folder.join("RELEASE.txt"), release_text(p, &name)).map_err(|e| e.to_string())?;
    Ok(Saved { folder, readme })
}
