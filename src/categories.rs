//! Categories: a project can be filed under one named category, and the window shows one tab per
//! category. Pure logic, no Windows code, so it is unit-tested like the rest of the library.

use super::*;

pub const MAX_CATEGORY_LEN: usize = 40;
pub const MAX_CATEGORIES: usize = 50;

/// One line, single spaces, at most MAX_CATEGORY_LEN characters. Empty = no category.
pub fn clean_category(s: &str) -> String {
    let joined = s.split_whitespace().collect::<Vec<_>>().join(" ");
    joined.chars().take(MAX_CATEGORY_LEN).collect::<String>().trim().to_string()
}

/// Category names are compared without regard to case ("games" and "Games" are the same tab).
pub fn same_category(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// The categories to offer: the saved list first (in the order the user created them), then any that
/// projects use but the list lacks (for example after an import), A-Z. No duplicates, at most
/// MAX_CATEGORIES.
pub fn all_categories(saved: &[String], projects: &[Project]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for c in saved {
        let c = clean_category(c);
        if !c.is_empty() && !out.iter().any(|o| same_category(o, &c)) {
            out.push(c);
        }
    }
    let mut extra: Vec<String> = Vec::new();
    for p in projects {
        if let Some(c) = p.category.as_deref().filter(|c| !c.is_empty()) {
            if !out.iter().chain(extra.iter()).any(|o| same_category(o, c)) {
                extra.push(c.to_string());
            }
        }
    }
    extra.sort_by_key(|c| c.to_lowercase());
    out.extend(extra);
    out.truncate(MAX_CATEGORIES);
    out
}

/// The maker or platform behind a category named after a system; its colour tints the tab.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Brand {
    PlayStation,
    Xbox,
    Nintendo,
    Sega,
    Arcade,
    Apple,
    Android,
    Pc,
}

impl Brand {
    /// Tab colour: close to the brand's own, lightened where needed to read on a dark background.
    pub fn rgb(self) -> Rgb {
        match self {
            Brand::PlayStation => Rgb(0x5A, 0x78, 0xFF), // indigo-blue
            Brand::Sega => Rgb(0x1F, 0xAE, 0xFF),        // azure
            Brand::Xbox => Rgb(0x3D, 0xDC, 0x4A),
            Brand::Nintendo => Rgb(0xFF, 0x3B, 0x4E),
            Brand::Arcade => Rgb(0xFF, 0x9F, 0x1C),
            Brand::Apple => Rgb(0xC5, 0xCA, 0xD6),
            Brand::Android => Rgb(0xA4, 0xD6, 0x5E),
            Brand::Pc => Rgb(0xFF, 0xD2, 0x3F),
        }
    }
}

/// The brand of a category named after a system ("PS4", "X360", "NS2", "MODEL3", "iOS", "DOS" ...);
/// `None` for any other name.
pub fn system_brand(name: &str) -> Option<Brand> {
    let n: String = name.chars().filter(|c| !c.is_whitespace() && *c != '-').collect::<String>().to_uppercase();
    let numbered = |prefix: &str| n.strip_prefix(prefix).is_some_and(|r| !r.is_empty() && r.chars().all(|c| c.is_ascii_digit()));
    let one_of = |list: &[&str]| list.contains(&n.as_str());
    if numbered("PS") || one_of(&["PSP", "PSX", "VITA", "PSVITA", "PLAYSTATION"]) || n.starts_with("PLAYSTATION") {
        Some(Brand::PlayStation)
    } else if n.starts_with("XBOX") || one_of(&["X360", "XB360", "XONE", "XSX"]) {
        Some(Brand::Xbox)
    } else if numbered("NS") || n == "NS" || n.starts_with("SWITCH") || one_of(&["WII", "WIIU", "3DS", "DS", "NDS", "N64", "GC", "GCN", "GAMECUBE", "SNES", "NES", "GBA", "GBC", "GB"]) {
        Some(Brand::Nintendo)
    } else if numbered("MODEL") || one_of(&["SEGA", "NAOMI", "DREAMCAST", "DC", "SATURN", "GENESIS", "MEGADRIVE", "MD", "MASTERSYSTEM", "SMS", "GAMEGEAR", "GG", "SEGACD"]) {
        Some(Brand::Sega)
    } else if one_of(&["ARCADE", "MAME", "NEOGEO", "CPS1", "CPS2", "CPS3", "ATOMISWAVE"]) {
        Some(Brand::Arcade)
    } else if one_of(&["IOS", "IPADOS", "TVOS", "MACOS", "MAC", "APPLE"]) {
        Some(Brand::Apple)
    } else if n == "ANDROID" {
        Some(Brand::Android)
    } else if one_of(&["DOS", "MSDOS", "WINDOWS", "WIN", "WIN32", "PC", "STEAM", "LINUX"]) {
        Some(Brand::Pc)
    } else {
        None
    }
}

/// Projects in a tab (`None` = all): the number shown in the small square on the tab.
pub fn project_count(projects: &[Project], filter: Option<&str>) -> usize {
    projects.iter().filter(|p| in_category(p, filter)).count()
}

/// Whether a project belongs to a tab. `None` is the "All" tab.
pub fn in_category(p: &Project, filter: Option<&str>) -> bool {
    match filter {
        None => true,
        Some(f) => p.category.as_deref().is_some_and(|c| same_category(c, f)),
    }
}

/// Projects of a tab (`None` = all) with a release that has not been marked as seen: the number on
/// the tab's badge.
pub fn update_count(projects: &[Project], filter: Option<&str>) -> usize {
    projects.iter().filter(|p| in_category(p, filter) && has_update(p)).count()
}

/// What the badge says: the number, or "99+" beyond that.
pub fn badge_text(n: usize) -> String {
    if n > 99 { "99+".to_string() } else { n.to_string() }
}

/// Keep only the rows (indexes into `projects`) shown in the tab, in the same order.
pub fn filter_order(projects: &[Project], order: Vec<usize>, filter: Option<&str>) -> Vec<usize> {
    order.into_iter().filter(|&i| in_category(&projects[i], filter)).collect()
}

/// Make sure a typed category exists in the saved list and return the spelling to store. The spelling
/// of an existing category wins over the typed one ("games" -> "Games"). `Ok(None)` for blank input
/// (no category); `Err` when the list is full.
pub fn register_category(data: &mut Data, typed: &str) -> Result<Option<String>, String> {
    let text = clean_category(typed);
    if text.is_empty() {
        return Ok(None);
    }
    let known = all_categories(&data.settings.categories, &data.projects);
    if let Some(k) = known.iter().find(|k| same_category(k, &text)) {
        if !data.settings.categories.iter().any(|c| same_category(c, k)) {
            data.settings.categories.push(k.clone()); // used by projects only so far: keep it from now on
        }
        return Ok(Some(k.clone()));
    }
    if known.len() >= MAX_CATEGORIES {
        return Err(tr!("There can be at most {} categories.", MAX_CATEGORIES));
    }
    data.settings.categories.push(text.clone());
    Ok(Some(text))
}

/// File the projects with these keys under `typed` (blank = remove their category). Returns the stored
/// category name, or an error message (nothing is changed then).
pub fn assign_category(data: &mut Data, keys: &[String], typed: &str) -> Result<Option<String>, String> {
    let cat = register_category(data, typed)?;
    for p in data.projects.iter_mut().filter(|p| keys.contains(&project_key(p))) {
        p.category = cat.clone();
    }
    Ok(cat)
}

/// Delete a category. Its projects stay in the list, without a category. Returns how many projects
/// that was.
pub fn remove_category(data: &mut Data, name: &str) -> usize {
    data.settings.categories.retain(|c| !same_category(c, name));
    let mut moved = 0;
    for p in data.projects.iter_mut() {
        if p.category.as_deref().is_some_and(|c| same_category(c, name)) {
            p.category = None;
            moved += 1;
        }
    }
    moved
}

// ---------------------------------------------------------------------------
// Sort by system: "Gran Turismo 7 (PS4)" -> category "PS4"
// ---------------------------------------------------------------------------
/// Parenthesised words that are not a system.
const NOT_A_SYSTEM: [&str; 12] = ["ALT", "DLC", "HD", "VR", "NEW", "OLD", "BETA", "DEMO", "WIP", "TEST", "DEV", "MOD"];
/// Systems that are not written in capitals.
const MIXED_CASE_SYSTEMS: [&str; 17] = [
    "Wii", "WiiU", "iOS", "Android", "Mac", "macOS", "DOS", "Switch", "Linux", "Windows", "Dreamcast", "Saturn", "Genesis", "Amiga", "Vita", "Xbox", "Steam",
];

fn looks_like_system(t: &str) -> bool {
    let n = t.chars().count();
    if !(2..=12).contains(&n) || !t.chars().all(|c| c.is_ascii_alphanumeric() || c == ' ') || !t.chars().any(|c| c.is_ascii_alphabetic()) {
        return false;
    }
    let up = t.to_uppercase();
    if NOT_A_SYSTEM.contains(&up.as_str()) {
        return false;
    }
    MIXED_CASE_SYSTEMS.iter().any(|s| s.eq_ignore_ascii_case(t)) || t == up
}

/// The system written in parentheses in a project's name: the first group that looks like one
/// ("PS4", "X360", "3DS", "XBOX SE X", "WiiU"), as typed. Groups like "(ALT)" or "(ReGPU)" are skipped.
pub fn system_tag(name: &str) -> Option<String> {
    let mut rest = name;
    while let Some(open) = rest.find('(') {
        let after = &rest[open + 1..];
        let close = after.find(')')?;
        let tok = after[..close].split_whitespace().collect::<Vec<_>>().join(" ");
        if looks_like_system(&tok) {
            return Some(tok);
        }
        rest = &after[close + 1..];
    }
    None
}

/// What "Sort by system" would do: the categories to use and the projects (by key) that go into
/// each, biggest group first. Only projects without a category are considered, so nothing the user
/// chose by hand is overwritten.
pub struct SystemPlan {
    pub groups: Vec<(String, Vec<String>)>,
    /// Projects without a category whose name shows no system.
    pub no_system: usize,
    /// Projects that already have a category (left alone).
    pub already_filed: usize,
}

pub fn plan_by_system(data: &Data) -> SystemPlan {
    let mut groups: Vec<(String, Vec<String>)> = Vec::new();
    let (mut no_system, mut already_filed) = (0, 0);
    for p in &data.projects {
        if p.category.is_some() {
            already_filed += 1;
            continue;
        }
        match system_tag(&display_name(p)) {
            Some(tag) => match groups.iter_mut().find(|g| same_category(&g.0, &tag)) {
                Some(g) => g.1.push(project_key(p)),
                None => groups.push((clean_category(&tag), vec![project_key(p)])),
            },
            None => no_system += 1,
        }
    }
    groups.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase())));
    SystemPlan { groups, no_system, already_filed }
}

/// Carry the plan out. Returns (projects filed, projects left out because the category limit was
/// reached).
pub fn apply_system_plan(data: &mut Data, plan: &SystemPlan) -> (usize, usize) {
    let (mut done, mut left_out) = (0, 0);
    for (cat, keys) in &plan.groups {
        match assign_category(data, keys, cat) {
            Ok(_) => done += keys.len(),
            Err(_) => left_out += keys.len(),
        }
    }
    (done, left_out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn p(owner: &str, repo: &str, cat: Option<&str>) -> Project {
        let mut p = normalize_project(&json!({"owner": owner, "repo": repo})).unwrap();
        p.category = cat.map(String::from);
        p
    }

    fn data(cats: &[&str], projects: Vec<Project>) -> Data {
        let mut d = Data::default();
        d.settings.categories = cats.iter().map(|c| c.to_string()).collect();
        d.projects = projects;
        d
    }

    #[test]
    fn cleaning_and_comparison() {
        assert_eq!(clean_category("  Retro   games \n"), "Retro games");
        assert_eq!(clean_category(""), "");
        assert_eq!(clean_category(&"x".repeat(100)).chars().count(), MAX_CATEGORY_LEN);
        assert!(same_category("Games", "gAMES"));
        assert!(!same_category("Games", "Game"));
    }

    #[test]
    fn category_list_merges_saved_and_used() {
        let projects = vec![p("a", "x", Some("Tools")), p("a", "y", Some("games")), p("a", "z", None)];
        // saved order first (user order, not A-Z), then categories only projects use, A-Z; no duplicates
        let list = all_categories(&["Zeta".to_string(), "Games".to_string(), "zeta".to_string(), "  ".to_string()], &projects);
        assert_eq!(list, ["Zeta", "Games", "Tools"]);
        assert!(all_categories(&[], &[]).is_empty());
    }

    #[test]
    fn filtering_keeps_the_sort_order() {
        let projects = vec![p("a", "one", Some("Games")), p("a", "two", None), p("a", "three", Some("games"))];
        let order = vec![2, 0, 1];
        assert_eq!(filter_order(&projects, order.clone(), None), [2, 0, 1]);
        assert_eq!(filter_order(&projects, order.clone(), Some("GAMES")), [2, 0]);
        assert_eq!(filter_order(&projects, order, Some("Nothing")), Vec::<usize>::new());
    }

    #[test]
    fn registering_reuses_the_existing_spelling() {
        let mut d = data(&["Games"], vec![p("a", "x", Some("Tools"))]);
        assert_eq!(register_category(&mut d, "  games "), Ok(Some("Games".into())));
        assert_eq!(d.settings.categories, ["Games"]);
        assert_eq!(register_category(&mut d, "Music"), Ok(Some("Music".into())));
        assert_eq!(d.settings.categories, ["Games", "Music"]);
        // a category only projects used becomes part of the saved list
        assert_eq!(register_category(&mut d, "tools"), Ok(Some("Tools".into())));
        assert_eq!(d.settings.categories, ["Games", "Music", "Tools"]);
        assert_eq!(register_category(&mut d, "   "), Ok(None));
    }

    #[test]
    fn category_limit() {
        let names: Vec<String> = (0..MAX_CATEGORIES).map(|i| format!("c{}", i)).collect();
        let mut d = Data::default();
        d.settings.categories = names;
        assert!(register_category(&mut d, "one too many").is_err());
        assert_eq!(d.settings.categories.len(), MAX_CATEGORIES);
        assert_eq!(register_category(&mut d, "C3"), Ok(Some("c3".into()))); // known: fine
    }

    #[test]
    fn assigning_and_removing() {
        let mut d = data(&[], vec![p("a", "x", None), p("a", "y", None), p("a", "z", None)]);
        let keys = vec![project_key(&d.projects[0]), project_key(&d.projects[1])];
        assert_eq!(assign_category(&mut d, &keys, "Games"), Ok(Some("Games".into())));
        assert_eq!(d.projects[0].category.as_deref(), Some("Games"));
        assert_eq!(d.projects[2].category, None);
        assert_eq!(d.settings.categories, ["Games"]);
        // blank typed text takes the category away again
        assert_eq!(assign_category(&mut d, &keys[..1], ""), Ok(None));
        assert_eq!(d.projects[0].category, None);
        // deleting the category keeps the projects
        assert_eq!(remove_category(&mut d, "GAMES"), 1);
        assert_eq!(d.projects.len(), 3);
        assert!(d.projects.iter().all(|p| p.category.is_none()));
        assert!(d.settings.categories.is_empty());
    }

    #[test]
    fn storage_roundtrip_and_old_files() {
        let mut d = data(&["Games", "Tools"], vec![p("a", "x", Some("Games")), p("a", "y", None)]);
        d.projects[0].custom_name = Some("Pretty".into());
        let text = data_to_json(&d);
        let back = parse_data(&text).unwrap();
        assert_eq!(back.settings.categories, ["Games", "Tools"]);
        assert_eq!(back.projects[0].category.as_deref(), Some("Games"));
        assert_eq!(back.projects[1].category, None);
        // files without categories are byte-for-byte what the old version wrote: no new keys
        let plain = data_to_json(&data(&[], vec![p("a", "x", None)]));
        assert!(!plain.contains("categor"));
        // junk in the file is cleaned
        let v = parse_data(r#"{"settings": {"categories": ["  A  b ", 5, "a B", ""]}, "projects": [{"owner":"o","repo":"r","category":"  Mixed   Case "}]}"#).unwrap();
        assert_eq!(v.settings.categories, ["A b"]);
        assert_eq!(v.projects[0].category.as_deref(), Some("Mixed Case"));
        // an export carries the category with each project
        let export = build_export(&d.projects, "now");
        assert_eq!(export["projects"][0]["category"], "Games");
    }

    #[test]
    fn system_in_the_name() {
        let t = |n: &str| system_tag(n);
        assert_eq!(t("Gran Turismo 7 (PS4)"), Some("PS4".into()));
        assert_eq!(t("Forza Motorsport 2 (X360) (ReGPU)"), Some("X360".into()));
        assert_eq!(t("Infamous Second Son (PS4) (ALT)"), Some("PS4".into()));
        assert_eq!(t("Mario Kart World (NS2)"), Some("NS2".into()));
        assert_eq!(t("Super Mario 3D Land (3DS)"), Some("3DS".into()));
        assert_eq!(t("GTA VI (XBOX SE X)"), Some("XBOX SE X".into()));
        assert_eq!(t("Wario Land Shake It! (WiiU)"), Some("WiiU".into()));
        assert_eq!(t("Castlevania Grimoire of Souls (iOS)"), Some("iOS".into()));
        assert_eq!(t("Sega Rally 2 (MODEL3)"), Some("MODEL3".into()));
        // a later group is used when the first one is no system
        assert_eq!(t("Foo (ALT) (PS2)"), Some("PS2".into()));
        assert_eq!(t("Gears of War 1,2,3,4 (  X360 ) (COGBox)"), Some("X360".into()));
        // no system
        assert_eq!(t("Forza Horizon 2 ExtraOptions"), None);
        assert_eq!(t("Foo (ReGPU)"), None);
        assert_eq!(t("Foo (2019)"), None);
        assert_eq!(t("Foo (ps4)"), None); // lower case words with a digit ("v2", "mk2") are not taken for systems
        assert_eq!(t("Foo (v2)"), None);
        assert_eq!(t("Foo (a very long note)"), None);
        assert_eq!(t("Foo (unclosed"), None);
        assert_eq!(t(""), None);
    }

    #[test]
    fn sort_by_system_plan_and_apply() {
        let mut d = Data::default();
        let names = ["A (PS4)", "B (X360)", "C (PS4)", "D (PS4) (ALT)", "E", "F (X360)", "G (NS2)", "H (PS2)"];
        for (i, n) in names.iter().enumerate() {
            let mut p = p("o", &format!("r{}", i), None);
            p.custom_name = Some(n.to_string());
            d.projects.push(p);
        }
        d.projects[7].category = Some("My own".into()); // chosen by hand: never touched
        let plan = plan_by_system(&d);
        let summary: Vec<(String, usize)> = plan.groups.iter().map(|g| (g.0.clone(), g.1.len())).collect();
        assert_eq!(summary, [("PS4".to_string(), 3), ("X360".to_string(), 2), ("NS2".to_string(), 1)]);
        assert_eq!((plan.no_system, plan.already_filed), (1, 1));
        assert_eq!(apply_system_plan(&mut d, &plan), (6, 0));
        assert_eq!(d.projects[0].category.as_deref(), Some("PS4"));
        assert_eq!(d.projects[2].category.as_deref(), Some("PS4"));
        assert_eq!(d.projects[4].category, None);
        assert_eq!(d.projects[7].category.as_deref(), Some("My own"));
        assert_eq!(d.settings.categories, ["PS4", "X360", "NS2"]);
        // a second run finds nothing left to do
        let again = plan_by_system(&d);
        assert!(again.groups.is_empty());
        assert_eq!((again.no_system, again.already_filed), (1, 7));
    }

    #[test]
    fn sort_by_system_respects_the_category_limit() {
        let mut d = Data::default();
        d.settings.categories = (0..MAX_CATEGORIES - 1).map(|i| format!("c{}", i)).collect();
        for (i, n) in ["A (PS4)", "B (PS3)", "C (PS3)"].iter().enumerate() {
            let mut p = p("o", &format!("r{}", i), None);
            p.custom_name = Some(n.to_string());
            d.projects.push(p);
        }
        let plan = plan_by_system(&d);
        // PS3 (2 projects) is the bigger group and takes the last free slot; PS4 does not fit
        assert_eq!(apply_system_plan(&mut d, &plan), (2, 1));
        assert_eq!(d.projects[0].category, None);
        assert_eq!(d.projects[1].category.as_deref(), Some("PS3"));
    }

    #[test]
    fn badge_counts_follow_the_tabs() {
        let rel = |id: i64| Release { id: Id::Int(id), tag: format!("v{}", id), name: String::new(), published_at: String::new(), url: String::new(), prerelease: false, source: "release".into() };
        let mut projects = vec![p("a", "one", Some("Games")), p("a", "two", Some("games")), p("a", "three", Some("Tools")), p("a", "four", None), p("a", "five", Some("Games"))];
        for (i, pr) in projects.iter_mut().enumerate() {
            pr.latest = Some(rel(2));
            pr.seen_id = Some(Id::Int(if i == 1 { 2 } else { 1 })); // "two" is up to date, the others have news
        }
        projects[4].latest = None; // nothing known about it: no update
        assert_eq!(update_count(&projects, None), 3);
        assert_eq!(update_count(&projects, Some("Games")), 1);
        assert_eq!(update_count(&projects, Some("TOOLS")), 1);
        assert_eq!(update_count(&projects, Some("Nothing")), 0);
        assert_eq!(update_count(&[], None), 0);
        assert_eq!((badge_text(1).as_str(), badge_text(99).as_str(), badge_text(100).as_str(), badge_text(5000).as_str()), ("1", "99", "99+", "99+"));
    }

    #[test]
    fn systems_know_their_brand() {
        let all = [
            (Brand::PlayStation, vec!["PS1", "PS4", "ps5", "PS 2", "PSP", "PSVita", "PlayStation 4"]),
            (Brand::Xbox, vec!["X360", "XBOX", "XBOX SE X", "Xbox 360", "xone"]),
            (Brand::Nintendo, vec!["NS", "NS2", "WiiU", "Wii", "3DS", "N64", "GC", "SNES", "Switch 2"]),
            (Brand::Sega, vec!["MODEL3", "Model 2", "Dreamcast", "Saturn", "NAOMI", "Genesis"]),
            (Brand::Arcade, vec!["ARCADE", "MAME", "Neo Geo"]),
            (Brand::Apple, vec!["iOS", "macOS", "Mac"]),
            (Brand::Android, vec!["Android"]),
            (Brand::Pc, vec!["DOS", "MS-DOS", "Windows", "PC", "Linux"]),
        ];
        for (brand, names) in &all {
            for n in names {
                assert_eq!(system_brand(n), Some(*brand), "{}", n);
            }
        }
        for n in ["", "All", "Tools", "PSX2K", "PSA", "NSFW", "Productivity", "Models", "PS"] {
            assert_eq!(system_brand(n), None, "{}", n);
        }
    }

    #[test]
    fn brand_colours_are_distinct_and_readable_on_dark() {
        let brands = [Brand::PlayStation, Brand::Xbox, Brand::Nintendo, Brand::Sega, Brand::Arcade, Brand::Apple, Brand::Android, Brand::Pc];
        for (i, a) in brands.iter().enumerate() {
            let Rgb(r, g, b) = a.rgb();
            let luma = (r as u32 * 299 + g as u32 * 587 + b as u32 * 114) / 1000;
            assert!(luma >= 100, "{:?} is too dark ({})", a, luma);
            for other in &brands[i + 1..] {
                assert_ne!(a.rgb(), other.rgb(), "{:?} / {:?}", a, other);
            }
        }
    }

    #[test]
    fn project_counts_per_tab() {
        let projects = vec![p("a", "one", Some("Games")), p("a", "two", Some("games")), p("a", "three", None)];
        assert_eq!(project_count(&projects, None), 3);
        assert_eq!(project_count(&projects, Some("GAMES")), 2);
        assert_eq!(project_count(&projects, Some("x")), 0);
    }
}
