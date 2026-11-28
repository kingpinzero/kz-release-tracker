//! Finding the cover of a game in the public Libretro thumbnail archive.
//!
//! Libretro keeps one archive of box art per system, with files named like the game databases name
//! them: `Ridge Racer Type 4 (Europe) (En,Fr,De,Es,It).png`, sometimes with a prefix (`R4 - Ridge
//! Racer Type 4 (USA).png`). This module turns a project's name into a plain title, finds the files
//! that are that title, and ranks the regions. Nothing is bundled: the lists and the pictures are
//! downloaded by the user's own copy of the app, when the user asks for covers. No Windows code.

use super::*;

const HOST: &str = "https://thumbnails.libretro.com";
/// Largest file list or picture accepted.
const MAX_LIST_BYTES: usize = 8_000_000;
const MAX_BOXART_BYTES: usize = 6_000_000;
/// How long a saved file list is trusted.
const LIST_MAX_AGE_SECS: u64 = 30 * 24 * 3600;

/// The Libretro archive of a system named in a project ("PS1", "Saturn", "N64", "X360" ...).
pub fn libretro_system(name: &str) -> Option<&'static str> {
    let n: String = name.chars().filter(|c| !c.is_whitespace() && *c != '-' && *c != '_').collect::<String>().to_uppercase();
    Some(match n.as_str() {
        "PS1" | "PSX" | "PSONE" | "PS" | "PLAYSTATION" | "PLAYSTATION1" => "Sony - PlayStation",
        "PS2" | "PLAYSTATION2" => "Sony - PlayStation 2",
        "PS3" | "PLAYSTATION3" => "Sony - PlayStation 3",
        "PS4" | "PLAYSTATION4" => "Sony - PlayStation 4",
        "PSP" | "PLAYSTATIONPORTABLE" => "Sony - PlayStation Portable",
        "VITA" | "PSVITA" | "PSV" => "Sony - PlayStation Vita",
        "SATURN" | "SEGASATURN" => "Sega - Saturn",
        "DREAMCAST" | "DC" | "SEGADREAMCAST" => "Sega - Dreamcast",
        "GENESIS" | "MEGADRIVE" | "MD" | "SEGAGENESIS" => "Sega - Mega Drive - Genesis",
        "MASTERSYSTEM" | "SMS" => "Sega - Master System - Mark III",
        "GAMEGEAR" | "GG" => "Sega - Game Gear",
        "SEGACD" | "MEGACD" => "Sega - Mega-CD - Sega CD",
        "32X" | "SEGA32X" => "Sega - 32X",
        "N64" | "NINTENDO64" => "Nintendo - Nintendo 64",
        "SNES" | "SFC" | "SUPERNINTENDO" => "Nintendo - Super Nintendo Entertainment System",
        "NES" | "FAMICOM" => "Nintendo - Nintendo Entertainment System",
        "GB" | "GAMEBOY" => "Nintendo - Game Boy",
        "GBC" | "GAMEBOYCOLOR" => "Nintendo - Game Boy Color",
        "GBA" | "GAMEBOYADVANCE" => "Nintendo - Game Boy Advance",
        "GC" | "GCN" | "GAMECUBE" => "Nintendo - GameCube",
        "WII" => "Nintendo - Wii",
        "WIIU" => "Nintendo - Wii U",
        "DS" | "NDS" | "NINTENDODS" => "Nintendo - Nintendo DS",
        "3DS" | "N3DS" | "NINTENDO3DS" => "Nintendo - Nintendo 3DS",
        "XBOX" | "XB" | "OGXBOX" => "Microsoft - Xbox",
        "X360" | "XB360" | "XBOX360" => "Microsoft - Xbox 360",
        "NEOGEOCD" => "SNK - Neo Geo CD",
        "MAME" | "ARCADE" => "MAME",
        "DOS" | "MSDOS" => "DOS",
        "NAOMI" => "Sega - Naomi",
        "NAOMI2" => "Sega - Naomi 2",
        _ => return None,
    })
}

/// The archive to use for a project: the system written in its name, else the one named by its category.
pub fn system_for(p: &Project) -> Option<&'static str> {
    system_tag(&display_name(p)).and_then(|t| libretro_system(&t)).or_else(|| p.category.as_deref().and_then(libretro_system))
}

// ---------------------------------------------------------------------------
// Names
// ---------------------------------------------------------------------------
/// Without the groups in `(...)` and `[...]`.
fn strip_groups(s: &str) -> String {
    let (mut out, mut depth) = (String::new(), 0i32);
    for c in s.chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = (depth - 1).max(0),
            c if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Words a recompilation project adds to the game's own name.
const PROJECT_WORDS: [&str; 6] = ["recomp", "recompiled", "recompilation", "decomp", "decompilation", "port"];

/// The game's title as the databases write it: no system, year or other group, no "Recomp" at the end.
pub fn clean_title(name: &str) -> String {
    let mut words: Vec<&str> = Vec::new();
    let stripped = strip_groups(name);
    words.extend(stripped.split_whitespace());
    while words.len() > 1 && words.last().is_some_and(|w| PROJECT_WORDS.contains(&w.to_lowercase().as_str())) {
        words.pop();
    }
    words.join(" ")
}

/// Lower case, "&" as "and", no punctuation, single spaces.
pub fn normalise(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str(" and "),
            '\'' | '\u{2019}' => {}
            c if c.is_alphanumeric() => out.extend(c.to_lowercase()),
            _ => out.push(' '),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// "Legend of Zelda, The" -> "The Legend of Zelda" (also before a subtitle).
fn fix_article(base: &str) -> String {
    for art in ["The", "A", "An", "Der", "Die", "Das", "Le", "La", "Les", "El", "Il"] {
        let tail = format!(", {}", art);
        if let Some(head) = base.strip_suffix(tail.as_str()) {
            return format!("{} {}", art, head);
        }
        // "Legend of Zelda, The - Ocarina of Time"
        if let Some((head, rest)) = base.split_once(format!("{} - ", tail).as_str()) {
            return format!("{} {} - {}", art, head, rest);
        }
    }
    base.to_string()
}

/// How a file name relates to the wanted title.
#[derive(Debug, Clone, PartialEq)]
enum Kind {
    /// The same title (also with a prefix such as "R4 - ").
    Same,
    /// A similar title: for the user to judge.
    Similar,
}

fn title_kind(query: &str, file: &str) -> Option<Kind> {
    let nq = normalise(query);
    if nq.is_empty() {
        return None;
    }
    let base = fix_article(&strip_groups(file));
    if normalise(&base) == nq {
        return Some(Kind::Same);
    }
    // "R4 - Ridge Racer Type 4": what follows a " - " is the title
    let mut rest = base.as_str();
    while let Some((_, after)) = rest.split_once(" - ") {
        if normalise(after) == nq {
            return Some(Kind::Same);
        }
        rest = after;
    }
    let (a, b): (std::collections::HashSet<&str>, std::collections::HashSet<String>) = (nq.split(' ').collect(), normalise(&base).split(' ').map(String::from).collect());
    let inter = a.iter().filter(|w| b.contains(**w)).count();
    let union = a.len() + b.len() - inter;
    (union > 0 && inter * 100 / union >= 75).then_some(Kind::Similar)
}

/// Lower is better: USA, then World, Europe, Japan, the rest; demos, betas and the like last.
fn rank(file: &str) -> (u32, usize, String) {
    let tags: String = {
        let mut t = String::new();
        let (mut depth, mut cur) = (0, String::new());
        for c in file.chars() {
            match c {
                '(' | '[' => {
                    depth += 1;
                    cur.clear();
                }
                ')' | ']' if depth > 0 => {
                    depth -= 1;
                    t.push_str(&cur.to_lowercase());
                    t.push('|');
                }
                c if depth > 0 => cur.push(c),
                _ => {}
            }
        }
        t
    };
    let mut r = if tags.contains("usa") {
        0
    } else if tags.contains("world") {
        1
    } else if tags.contains("europe") {
        2
    } else if tags.contains("japan") {
        3
    } else {
        4
    };
    if ["demo", "beta", "proto", "sample", "bonus", "collector", "promo", "kiosk", "preview", "unl"].iter().any(|w| tags.contains(w)) {
        r += 20;
    }
    if tags.contains("disc 2") || tags.contains("disc 3") || tags.contains("disc 4") {
        r += 5;
    }
    (r, file.len(), file.to_string())
}

/// What the archive has for a title.
#[derive(Debug, Clone, PartialEq)]
pub enum Verdict {
    /// The title is there: this file (the best region).
    Sure(String),
    /// Nothing is certain: files to choose from.
    Choose(Vec<String>),
    None,
}

pub fn find_cover(title: &str, index: &[String]) -> Verdict {
    let mut same: Vec<&String> = Vec::new();
    let mut similar: Vec<&String> = Vec::new();
    for f in index {
        match title_kind(title, f) {
            Some(Kind::Same) => same.push(f),
            Some(Kind::Similar) => similar.push(f),
            None => {}
        }
    }
    if let Some(best) = same.iter().min_by_key(|f| rank(f)) {
        return Verdict::Sure((*best).clone());
    }
    if similar.is_empty() {
        return Verdict::None;
    }
    similar.sort_by_key(|f| rank(f));
    Verdict::Choose(similar.into_iter().take(12).cloned().collect())
}

/// The files that are the title, every region, best first: for a person who wants to choose.
pub fn same_title_files(title: &str, index: &[String]) -> Vec<String> {
    let mut v: Vec<String> = index.iter().filter(|f| title_kind(title, f) == Some(Kind::Same)).cloned().collect();
    v.sort_by_key(|f| rank(f));
    v
}

// ---------------------------------------------------------------------------
// Addresses and file lists
// ---------------------------------------------------------------------------
fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() + 0 && i + 2 <= b.len() - 1 + 0 {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn repo_of(system: &str) -> String {
    system.replace(' ', "_")
}

pub fn list_url(system: &str) -> String {
    format!("{}/{}/Named_Boxarts/", HOST, encode(system))
}

/// GitHub's tree of a folder of the archive: "HEAD" is the root, or a tree's id.
fn tree_url(system: &str, tree: &str) -> String {
    format!("https://api.github.com/repos/libretro-thumbnails/{}/git/trees/{}", encode(&repo_of(system)), encode(tree))
}

/// Where a picture can be had: GitHub's copy first, then the Libretro server.
pub fn image_urls(system: &str, file: &str) -> [String; 2] {
    [
        format!("https://raw.githubusercontent.com/libretro-thumbnails/{}/HEAD/Named_Boxarts/{}.png", encode(&repo_of(system)), encode(file)),
        format!("{}/{}/Named_Boxarts/{}.png", HOST, encode(system), encode(file)),
    ]
}

/// The file names (without ".png") in the server's directory page.
pub fn parse_list_html(html: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = html;
    while let Some(p) = rest.find("href=\"") {
        let after = &rest[p + 6..];
        let Some(end) = after.find('"') else { break };
        let href = &after[..end];
        rest = &after[end..];
        if href.starts_with('?') || href.starts_with('/') || href.ends_with('/') || href.starts_with("http") {
            continue;
        }
        let name = decode(href).replace("&amp;", "&");
        if let Some(stem) = name.strip_suffix(".png") {
            out.push(stem.to_string());
        }
    }
    out.sort();
    out.dedup();
    out
}

/// The id of the `Named_Boxarts` folder in the root tree of an archive.
pub fn parse_root(v: &Value) -> Option<String> {
    v.get("tree")?
        .as_array()?
        .iter()
        .find(|e| e.get("path").and_then(|p| p.as_str()) == Some("Named_Boxarts") && e.get("type").and_then(|t| t.as_str()) == Some("tree"))?
        .get("sha")?
        .as_str()
        .map(String::from)
}

/// The file names (without ".png") in the tree of the `Named_Boxarts` folder.
pub fn parse_folder(v: &Value) -> Vec<String> {
    let mut out: Vec<String> = v
        .get("tree")
        .and_then(|t| t.as_array())
        .map(|a| a.iter().filter_map(|e| e.get("path").and_then(|p| p.as_str())).filter_map(|p| p.strip_suffix(".png")).filter(|f| !f.contains('/')).map(String::from).collect())
        .unwrap_or_default();
    out.sort();
    out.dedup();
    out
}

/// The list through GitHub's API: the root tree, then the folder's tree (two small requests).
fn list_from_github(net: &dyn Net, system: &str) -> Result<Vec<String>, GitHubError> {
    let root = net.http_json(&tree_url(system, "HEAD"))?;
    let id = parse_root(&root).ok_or_else(GitHubError::not_found)?;
    let v = parse_folder(&net.http_json(&tree_url(system, &id))?);
    if v.is_empty() {
        Err(GitHubError::not_found())
    } else {
        Ok(v)
    }
}

fn list_cache_path(dir: &std::path::Path, system: &str) -> std::path::PathBuf {
    dir.join(format!("list-{}.txt", repo_of(system).replace(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '-', "")))
}

/// The files of a system's archive: from the saved list when it is recent, else downloaded and saved.
pub fn load_list(net: &dyn Net, dir: &std::path::Path, system: &str) -> Result<Vec<String>, GitHubError> {
    let path = list_cache_path(dir, system);
    if let Ok(meta) = std::fs::metadata(&path) {
        let fresh = meta.modified().ok().and_then(|m| m.elapsed().ok()).is_some_and(|e| e.as_secs() < LIST_MAX_AGE_SECS);
        if fresh {
            if let Ok(text) = std::fs::read_to_string(&path) {
                let v: Vec<String> = text.lines().filter(|l| !l.is_empty()).map(String::from).collect();
                if !v.is_empty() {
                    return Ok(v);
                }
            }
        }
    }
    let list = match list_from_github(net, system) {
        Ok(v) => v,
        Err(first) => {
            // the Libretro server's own directory page, as a second way
            match net.http_bytes(&list_url(system), MAX_LIST_BYTES).map(|b| parse_list_html(&String::from_utf8_lossy(&b))) {
                Ok(v) if !v.is_empty() => v,
                _ => return Err(first),
            }
        }
    };
    let _ = std::fs::create_dir_all(dir);
    let _ = std::fs::write(&path, list.join("\n"));
    Ok(list)
}

/// Download one cover and make it ready to keep (a small JPEG).
pub fn download_cover(net: &dyn Net, system: &str, file: &str) -> Result<Vec<u8>, GitHubError> {
    let mut last = GitHubError::not_found();
    for url in image_urls(system, file) {
        match net.http_bytes(&url, MAX_BOXART_BYTES) {
            Ok(bytes) => return prepare_cover(&bytes).map_err(|_| GitHubError::Other(t("The picture could not be read.").into())),
            Err(e) => last = e,
        }
    }
    Err(last)
}

// ---------------------------------------------------------------------------
// What to do for each project
// ---------------------------------------------------------------------------
/// One project to find a cover for.
#[derive(Debug, Clone)]
pub struct CoverJob {
    pub key: String,
    /// The name shown in the list.
    pub name: String,
    pub title: String,
    pub system: Option<&'static str>,
    pub has_cover: bool,
}

impl CoverJob {
    pub fn of(p: &Project, has_cover: bool) -> CoverJob {
        let name = display_name(p);
        CoverJob { key: project_key(p), title: clean_title(&name), name, system: system_for(p), has_cover }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Decision {
    Download(String),
    Choose(Vec<String>),
    AlreadyHad,
    NoSystem,
    NotFound,
    ListFailed(String),
}

/// `single`: the person asked for this one project, so an existing cover is replaced and, when the
/// archive has several versions (regions), they are offered. Otherwise (many projects) a cover that is
/// already there is never touched and only a sure match is taken.
pub fn decide(job: &CoverJob, list: Option<&Result<Vec<String>, String>>, single: bool) -> Decision {
    if !single && job.has_cover {
        return Decision::AlreadyHad;
    }
    if job.system.is_none() {
        return Decision::NoSystem;
    }
    let index = match list {
        Some(Ok(v)) => v,
        Some(Err(e)) => return Decision::ListFailed(e.clone()),
        None => return Decision::ListFailed(String::new()),
    };
    if single {
        let mut same = same_title_files(&job.title, index);
        return match same.len() {
            0 => match find_cover(&job.title, index) {
                Verdict::Choose(v) => Decision::Choose(v),
                Verdict::Sure(f) => Decision::Download(f),
                Verdict::None => Decision::NotFound,
            },
            1 => Decision::Download(same.remove(0)),
            _ => {
                same.truncate(12);
                Decision::Choose(same)
            }
        };
    }
    match find_cover(&job.title, index) {
        Verdict::Sure(f) => Decision::Download(f),
        _ => Decision::NotFound,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::MockNet;

    fn ps1() -> Vec<String> {
        [
            "Hi-Octane + Ridge Racer + Mortal Kombat 3 + Evolva (France)",
            "R4 - Ridge Racer Type 4 (Japan) (R4 + JogCon)",
            "R4 - Ridge Racer Type 4 (Japan, Asia)",
            "R4 - Ridge Racer Type 4 (USA)",
            "Ridge Racer (Europe)",
            "Ridge Racer (USA)",
            "Ridge Racer - High Spec Ver. _ Namco Catalogue '98 (Japan, Asia)",
            "Ridge Racer Revolution (USA)",
            "Ridge Racer Type 4 (Europe) (En,Fr,De,Es,It)",
            "Ridge Racer Type 4 Collectors Demo (Europe, Australia)",
            "Rally de Africa (Japan)",
            "Gran Turismo 2 (USA) (Arcade Mode)",
            "Gran Turismo 2 (USA) (Simulation Mode)",
            "Legend of Zelda, The - Ocarina of Time (USA)",
            "Crash Bandicoot (USA)",
            "Crash Bandicoot 2 - Cortex Strikes Back (USA)",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect()
    }


    fn job(title: &str, system: Option<&'static str>, has: bool) -> CoverJob {
        CoverJob { key: "k".into(), name: title.into(), title: title.into(), system, has_cover: has }
    }

    #[test]
    fn many_projects_never_touch_a_cover_that_is_there() {
        let list = Ok(ps1());
        let ps = Some("Sony - PlayStation");
        assert_eq!(decide(&job("Rally de Africa", ps, true), Some(&list), false), Decision::AlreadyHad);
        assert_eq!(decide(&job("Rally de Africa", ps, false), Some(&list), false), Decision::Download("Rally de Africa (Japan)".into()));
        assert_eq!(decide(&job("Rally de Africa", None, false), Some(&list), false), Decision::NoSystem);
        assert_eq!(decide(&job("Forza Horizon 2", ps, false), Some(&list), false), Decision::NotFound);
        // only a sure match in a batch
        assert_eq!(decide(&job("Crash Bandicoot Cortex Strikes Back", ps, false), Some(&list), false), Decision::NotFound);
        let failed: Result<Vec<String>, String> = Err("no internet".into());
        assert_eq!(decide(&job("Rally de Africa", ps, false), Some(&failed), false), Decision::ListFailed("no internet".into()));
    }

    #[test]
    fn one_project_offers_its_versions() {
        let list = Ok(ps1());
        let ps = Some("Sony - PlayStation");
        // one file: taken; several regions: the person chooses, best first
        assert_eq!(decide(&job("Rally de Africa", ps, true), Some(&list), true), Decision::Download("Rally de Africa (Japan)".into()));
        match decide(&job("Ridge Racer Type 4", ps, false), Some(&list), true) {
            Decision::Choose(v) => {
                assert_eq!(v[0], "R4 - Ridge Racer Type 4 (USA)");
                assert_eq!(v.len(), 4);
            }
            other => panic!("{:?}", other),
        }
        // a similar title is offered
        assert!(matches!(decide(&job("Crash Bandicoot Cortex Strikes Back", ps, false), Some(&list), true), Decision::Choose(_)));
        assert_eq!(decide(&job("Forza Horizon 2", ps, false), Some(&list), true), Decision::NotFound);
    }

    fn project(title: &str, category: Option<&str>) -> Project {
        Project {
            owner: "a".into(),
            repo: "b".into(),
            host: None,
            kind: None,
            title: title.into(),
            description: String::new(),
            html_url: String::new(),
            include_prereleases: true,
            fmt: Some(2),
            latest: None,
            seen_id: None,
            seen_tag: None,
            last_checked: String::new(),
            error: None,
            custom_name: None,
            category: category.map(String::from),
        }
    }

    #[test]
    fn a_job_reads_the_name_and_the_system() {
        let j = CoverJob::of(&project("Ridge Racer Type 4 Recomp (PS1)", None), false);
        assert_eq!((j.title.as_str(), j.system), ("Ridge Racer Type 4", Some("Sony - PlayStation")));
        // no system in the name: the category tells
        let j = CoverJob::of(&project("Daytona USA", Some("Saturn")), true);
        assert_eq!((j.title.as_str(), j.system, j.has_cover), ("Daytona USA", Some("Sega - Saturn"), true));
        assert_eq!(CoverJob::of(&project("Daytona USA", None), false).system, None);
        // a tag that is not a system ("ALT") is not mistaken for one
        assert_eq!(CoverJob::of(&project("Daytona USA (ALT)", Some("PS2")), false).system, Some("Sony - PlayStation 2"));
    }

    #[test]
    fn titles_are_cleaned() {
        assert_eq!(clean_title("Ridge Racer Type 4 (PS1)"), "Ridge Racer Type 4");
        assert_eq!(clean_title("Gran Turismo 7 (PS4) (2022)"), "Gran Turismo 7");
        assert_eq!(clean_title("Mario Kart 64 Recompiled"), "Mario Kart 64");
        assert_eq!(clean_title("Zelda 64 Recomp (N64)"), "Zelda 64");
        assert_eq!(clean_title("Recomp"), "Recomp");
        assert_eq!(normalise("Ridge Racer: Type-4 & Co."), "ridge racer type 4 and co");
    }

    #[test]
    fn the_right_title_is_found_in_the_best_region() {
        assert_eq!(find_cover("Ridge Racer Type 4", &ps1()), Verdict::Sure("R4 - Ridge Racer Type 4 (USA)".into()));
        assert_eq!(find_cover("Ridge Racer", &ps1()), Verdict::Sure("Ridge Racer (USA)".into()));
        assert_eq!(find_cover("Rally de Africa", &ps1()), Verdict::Sure("Rally de Africa (Japan)".into()));
        assert_eq!(find_cover("The Legend of Zelda - Ocarina of Time", &ps1()), Verdict::Sure("Legend of Zelda, The - Ocarina of Time (USA)".into()));
        assert_eq!(find_cover("ridge racer type 4", &ps1()), Verdict::Sure("R4 - Ridge Racer Type 4 (USA)".into()));
    }

    #[test]
    fn without_the_usa_one_the_next_region_wins() {
        let v: Vec<String> = ["Ridge Racer Type 4 (Europe) (En,Fr,De,Es,It)", "R4 - Ridge Racer Type 4 (Japan, Asia)", "Ridge Racer Type 4 Collectors Demo (Europe)"].iter().map(|s| s.to_string()).collect();
        assert_eq!(find_cover("Ridge Racer Type 4", &v), Verdict::Sure("Ridge Racer Type 4 (Europe) (En,Fr,De,Es,It)".into()));
    }

    #[test]
    fn similar_titles_are_offered_not_taken() {
        match find_cover("Crash Bandicoot Cortex Strikes Back", &ps1()) {
            Verdict::Choose(v) => assert!(v.iter().any(|f| f.starts_with("Crash Bandicoot 2"))),
            other => panic!("{:?}", other),
        }
        assert_eq!(find_cover("Forza Horizon 2", &ps1()), Verdict::None);
        assert_eq!(find_cover("", &ps1()), Verdict::None);
        // a short title must not match inside a longer one
        assert_eq!(find_cover("Racer", &ps1()), Verdict::None);
    }

    #[test]
    fn every_region_can_be_listed() {
        let all = same_title_files("Ridge Racer Type 4", &ps1());
        assert_eq!(all.len(), 4); // Japan twice, USA, Europe
        assert_eq!(all[0], "R4 - Ridge Racer Type 4 (USA)");
        assert_eq!(same_title_files("Gran Turismo 2", &ps1()).len(), 2);
    }

    #[test]
    fn systems_are_known_by_their_usual_names() {
        assert_eq!(libretro_system("PS1"), Some("Sony - PlayStation"));
        assert_eq!(libretro_system("Mega Drive"), Some("Sega - Mega Drive - Genesis"));
        assert_eq!(libretro_system("X360"), Some("Microsoft - Xbox 360"));
        assert_eq!(libretro_system("NS2"), None);
        assert_eq!(libretro_system("Switch"), None);
    }

    #[test]
    fn addresses_are_encoded() {
        let [a, b] = image_urls("Sony - PlayStation", "R4 - Ridge Racer Type 4 (USA)");
        assert_eq!(b, "https://thumbnails.libretro.com/Sony%20-%20PlayStation/Named_Boxarts/R4%20-%20Ridge%20Racer%20Type%204%20%28USA%29.png");
        assert!(a.starts_with("https://raw.githubusercontent.com/libretro-thumbnails/Sony_-_PlayStation/HEAD/Named_Boxarts/"));
        assert_eq!(list_url("Sega - Saturn"), "https://thumbnails.libretro.com/Sega%20-%20Saturn/Named_Boxarts/");
        assert_eq!(decode("A%20B%28c%29%e9"), "A B(c)\u{fffd}");
        assert_eq!(decode("100%"), "100%");
        assert_eq!(decode("%"), "%");
    }

    #[test]
    fn the_server_page_is_read() {
        let html = r#"<html><body><h1>Index of /Sony - PlayStation/Named_Boxarts/</h1><pre><a href="../">../</a>
<a href="Ridge%20Racer%20%28USA%29.png">Ridge Racer (USA).png</a>   01-Jan-2024 10:00  1M
<a href="Tom%20%26%20Jerry%20%28Europe%29.png">x</a>
<a href="Dragon%20Ball%20Z.png">x</a>
<a href="?C=N;O=D">Name</a> <a href="readme.txt">x</a></pre>"#;
        assert_eq!(parse_list_html(html), vec!["Dragon Ball Z", "Ridge Racer (USA)", "Tom & Jerry (Europe)"]);
    }

    #[test]
    fn the_github_trees_are_read() {
        let root: Value = serde_json::json!({"tree":[
            {"path":"Named_Snaps","type":"tree","sha":"111"},
            {"path":"Named_Boxarts","type":"tree","sha":"abc123"}]});
        assert_eq!(parse_root(&root), Some("abc123".to_string()));
        assert_eq!(parse_root(&serde_json::json!({"tree":[]})), None);
        let folder: Value = serde_json::json!({"tree":[
            {"path":"Ridge Racer (USA).png","type":"blob"},
            {"path":"readme.txt","type":"blob"},
            {"path":"Ridge Racer (USA).png","type":"blob"}]});
        assert_eq!(parse_folder(&folder), vec!["Ridge Racer (USA)".to_string()]);
    }

    fn tmp(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("kz-libretro-{}-{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn the_list_is_downloaded_once_and_kept() {
        let dir = tmp("list");
        let page = "<a href=\"Ridge%20Racer%20%28USA%29.png\">x</a>";
        let net = MockNet::new(Ok(String::new())).bytes(&list_url("Sony - PlayStation"), Ok(page.as_bytes().to_vec()));
        assert_eq!(load_list(&net, &dir, "Sony - PlayStation").unwrap(), vec!["Ridge Racer (USA)".to_string()]);
        let none = MockNet::new(Ok(String::new())); // no network at all: the saved list serves
        assert_eq!(load_list(&none, &dir, "Sony - PlayStation").unwrap(), vec!["Ridge Racer (USA)".to_string()]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_list_comes_from_github_in_two_steps() {
        let dir = tmp("tree");
        let base = "https://api.github.com/repos/libretro-thumbnails/Sega_-_Saturn/git/trees/";
        let net = MockNet::new(Ok(String::new()))
            .url(&format!("{}HEAD", base), Ok(serde_json::json!({"tree":[{"path":"Named_Boxarts","type":"tree","sha":"abc"}]})))
            .url(&format!("{}abc", base), Ok(serde_json::json!({"tree":[{"path":"Daytona USA (USA).png","type":"blob"}]})));
        assert_eq!(load_list(&net, &dir, "Sega - Saturn").unwrap(), vec!["Daytona USA (USA)".to_string()]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn when_github_fails_the_server_page_is_read() {
        let dir = tmp("page");
        let page = "<a href=\"Daytona%20USA%20%28USA%29.png\">x</a>";
        let net = MockNet::new(Ok(String::new())).bytes(&list_url("Sega - Saturn"), Ok(page.as_bytes().to_vec()));
        assert_eq!(load_list(&net, &dir, "Sega - Saturn").unwrap(), vec!["Daytona USA (USA)".to_string()]);
        let _ = std::fs::remove_dir_all(&dir);
        let nothing = MockNet::new(Ok(String::new()));
        assert!(load_list(&nothing, &tmp("none"), "Sega - Saturn").is_err());
    }

    #[test]
    fn a_cover_is_downloaded_and_shrunk() {
        // a 600 x 600 PNG
        let mut png = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut png, 600, 600);
            enc.set_color(png::ColorType::Rgb);
            enc.set_depth(png::BitDepth::Eight);
            enc.write_header().unwrap().write_image_data(&vec![120u8; 600 * 600 * 3]).unwrap();
        }
        let [first, second] = image_urls("Sony - PlayStation", "Rally de Africa (Japan)");
        let net = MockNet::new(Ok(String::new())).bytes(&second, Ok(png)); // the first address fails: the second serves
        assert!(first.starts_with("https://raw.githubusercontent.com/"));
        let jpg = download_cover(&net, "Sony - PlayStation", "Rally de Africa (Japan)").unwrap();
        let pm = read_cover(&jpg).unwrap();
        assert_eq!((pm.w, pm.h), (256, 256));
        let bad = MockNet::new(Ok(String::new()));
        assert!(download_cover(&bad, "Sony - PlayStation", "x").is_err());
    }
}
