//! A better display name for a new project. A repository is often called by an abbreviation
//! (`MKW`) while its README says what it really is (`Mario Kart World`). When a project is added,
//! the name is taken from the README's title, or from the words an abbreviation stands for.
//!
//! Pure logic, no Windows code. The README is fetched through the `Net` trait like everything else.

use super::*;

/// Only the first part of a README is read.
pub const MAX_README_BYTES: usize = 64 * 1024;
const MAX_INTRO_LINES: usize = 120;
const MAX_INTRO_CHARS: usize = 20_000;
const MAX_TITLE_CHARS: usize = 60;
const MAX_TITLE_WORDS: usize = 6;

/// Titles that say nothing about the project.
const GENERIC_TITLES: [&str; 22] = [
    "readme", "read me", "introduction", "intro", "overview", "about", "about this project", "description", "documentation", "docs", "contents",
    "table of contents", "getting started", "installation", "usage", "features", "project", "welcome", "license", "demo", "news", "changelog",
];

// ---------------------------------------------------------------------------
// Fetching
// ---------------------------------------------------------------------------
/// Standard (and URL-safe) base64; whitespace is ignored, as GitHub wraps its lines.
pub fn base64_decode(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() / 4 * 3);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' => break,
            b' ' | b'\t' | b'\r' | b'\n' => continue,
            _ => return None,
        } as u32;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

/// The README of a GitHub repository. `None` when it has none or it cannot be read: the name hint is
/// optional, so no error is ever reported (a rate limit, for instance, just means no hint).
pub fn fetch_readme(net: &dyn Net, owner: &str, repo: &str, token: &str) -> Option<String> {
    let bytes = fetch_readme_bytes(net, owner, repo, token)?;
    Some(String::from_utf8_lossy(&bytes[..bytes.len().min(MAX_README_BYTES)]).into_owned())
}

/// The whole README file as it is (to keep a copy of it).
pub fn fetch_readme_bytes(net: &dyn Net, owner: &str, repo: &str, token: &str) -> Option<Vec<u8>> {
    let d = net.api_get(&format!("/repos/{}/{}/readme", owner, repo), token).ok()?;
    if d.get("encoding").and_then(|e| e.as_str()) != Some("base64") {
        return None;
    }
    base64_decode(d.get("content")?.as_str()?)
}

// ---------------------------------------------------------------------------
// Cleaning markdown
// ---------------------------------------------------------------------------
/// `chars[start] == '['`: for `[text](url)` the text and the index just after the `)`.
fn md_link_at(chars: &[char], start: usize) -> Option<(String, usize)> {
    let mut depth = 0i32;
    let mut i = start;
    while i < chars.len() {
        match chars[i] {
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            _ => {}
        }
        i += 1;
    }
    if i >= chars.len() || chars.get(i + 1) != Some(&'(') {
        return None;
    }
    let inner: String = chars[start + 1..i].iter().collect();
    let mut j = i + 2;
    let mut d = 1;
    while j < chars.len() {
        match chars[j] {
            '(' => d += 1,
            ')' => {
                d -= 1;
                if d == 0 {
                    return Some((inner, j + 1));
                }
            }
            _ => {}
        }
        j += 1;
    }
    None
}

/// Drop images (badges, logos) and HTML tags, keep the text of links.
fn strip_inline(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '!' && chars.get(i + 1) == Some(&'[') {
            if let Some((_, end)) = md_link_at(&chars, i + 1) {
                i = end;
                continue;
            }
        }
        if c == '[' {
            if let Some((text, end)) = md_link_at(&chars, i) {
                out.push_str(&strip_inline(&text));
                i = end;
                continue;
            }
        }
        if c == '<' && chars.get(i + 1).is_some_and(|n| n.is_ascii_alphabetic() || *n == '/' || *n == '!') {
            if let Some(j) = chars[i..].iter().take(300).position(|&x| x == '>') {
                out.push(' ');
                i += j + 1;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

fn is_emoji(c: char) -> bool {
    matches!(c as u32, 0x1F000..=0x1FAFF | 0x2600..=0x27BF | 0x2B00..=0x2BFF | 0xFE00..=0xFE0F | 0x200D)
}

/// One line of README text as plain words.
fn plain_text(raw: &str) -> String {
    let t = decode_entities(&strip_inline(raw));
    let t: String = t.chars().filter(|&c| !is_emoji(c) && !matches!(c, '*' | '`' | '[' | ']')).collect();
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn clean_heading(raw: &str) -> String {
    let t = plain_text(raw);
    t.trim_matches(|c: char| c.is_whitespace() || ":-–—|_·•".contains(c)).to_string()
}

fn lines_with_offset(s: &str) -> Vec<(usize, &str)> {
    let mut v = Vec::new();
    let mut off = 0;
    for l in s.split_inclusive('\n') {
        v.push((off, l.trim_end_matches(['\n', '\r'])));
        off += l.len();
    }
    v
}

fn is_fence(line: &str) -> bool {
    let t = line.trim_start();
    t.starts_with("```") || t.starts_with("~~~")
}

/// "Title ##" -> "Title" (but "Learning C#" stays as it is).
fn strip_closing_hashes(s: &str) -> &str {
    let t = s.trim_end();
    let u = t.trim_end_matches('#');
    if u.len() < t.len() && u.ends_with(' ') { u.trim_end() } else { t }
}

// ---------------------------------------------------------------------------
// The README's title
// ---------------------------------------------------------------------------
fn shorten_title(h: &str) -> String {
    if h.chars().count() > 40 || h.split_whitespace().count() > MAX_TITLE_WORDS {
        for sep in [" - ", " – ", " — ", " | ", ": "] {
            if let Some((head, _)) = h.split_once(sep) {
                return head.trim().to_string();
            }
        }
    }
    h.to_string()
}

fn plausible_title(h: &str) -> bool {
    let n = h.chars().count();
    if n == 0 || n > MAX_TITLE_CHARS || h.split_whitespace().count() > MAX_TITLE_WORDS {
        return false;
    }
    let low = h.to_lowercase();
    h.chars().any(|c| c.is_alphanumeric()) && !h.contains(". ") && !low.starts_with("http") && !GENERIC_TITLES.contains(&low.as_str())
}

/// The first usable level-1 heading of a README: `# Title`, `Title` over `=====`, or `<h1>Title</h1>`.
/// Badges, links, emoji and tags are removed; generic headings ("Introduction") and whole sentences
/// are skipped.
pub fn readme_title(readme: &str) -> Option<String> {
    let lines = lines_with_offset(readme);
    let mut found: Vec<(usize, String)> = Vec::new();
    let mut fenced = false;
    for (i, &(off, line)) in lines.iter().enumerate() {
        if is_fence(line) {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        let t = line.trim_start();
        if let Some(rest) = t.strip_prefix("# ") {
            found.push((off, strip_closing_hashes(rest).to_string()));
        } else if !t.is_empty() && !t.starts_with(['#', '<', '>', '-', '*', '+', '!', '[', '|', '=']) {
            if let Some(&(_, next)) = lines.get(i + 1) {
                let n = next.trim();
                if n.len() >= 2 && n.chars().all(|c| c == '=') {
                    found.push((off, t.to_string()));
                }
            }
        }
    }
    let mut pos = 0;
    while let Some(at) = find_open(readme, "h1", pos) {
        let Some(gt) = readme[at..].find('>').map(|g| at + g) else { break };
        let Some(close) = readme[gt + 1..].find("</h1>").map(|c| gt + 1 + c) else { break };
        found.push((at, readme[gt + 1..close].to_string()));
        pos = close + 5;
    }
    found.sort_by_key(|f| f.0);
    for (_, raw) in found {
        let h = shorten_title(&clean_heading(&raw));
        if plausible_title(&h) {
            return Some(h);
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Abbreviations: "MKW" -> "Mario Kart World"
// ---------------------------------------------------------------------------
/// 2 to 8 plain letters: it could be an abbreviation.
pub fn acronym_like(s: &str) -> bool {
    (2..=8).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphabetic())
}

fn is_connector(w: &str) -> bool {
    matches!(w, "of" | "the" | "and" | "for" | "in" | "on" | "to" | "a" | "an" | "de" | "la" | "le" | "von" | "di" | "da" | "du" | "des" | "del" | "&")
}

fn is_separator(c: char) -> bool {
    matches!(c, '.' | ',' | ';' | ':' | '!' | '?' | '(' | ')' | '[' | ']' | '{' | '}' | '"' | '“' | '”' | '|' | '/' | '\\' | '—' | '–' | '•' | '·' | '=' | '\n')
}

/// Match the letters against capitalised words starting at words[0]; lower-case connecting words
/// ("of", "the") may sit in between. Returns how many words were used.
fn match_initials(words: &[&str], letters: &[char]) -> Option<usize> {
    let mut idx = 0;
    for (k, &l) in letters.iter().enumerate() {
        loop {
            let w = *words.get(idx)?;
            let first = w.chars().next()?;
            if first.is_uppercase() && first.to_uppercase().next() == Some(l) {
                idx += 1;
                break;
            }
            if k > 0 && is_connector(w) {
                idx += 1;
                continue;
            }
            return None;
        }
    }
    Some(idx)
}

/// The words an abbreviation stands for, if the text spells them out: "MKW" and
/// "... the Mario Kart World decompilation" give "Mario Kart World". The words must be capitalised and
/// in one phrase (no punctuation in between).
pub fn find_expansion(acronym: &str, text: &str) -> Option<String> {
    if !acronym_like(acronym) {
        return None;
    }
    let letters: Vec<char> = acronym.chars().map(|c| c.to_ascii_uppercase()).collect();
    for segment in text.split(is_separator) {
        let words: Vec<&str> = segment.split_whitespace().collect();
        for start in 0..words.len() {
            if let Some(n) = match_initials(&words[start..], &letters) {
                return Some(words[start..start + n].join(" "));
            }
        }
    }
    None
}

/// The first lines of a README as plain text (no code blocks, no badges).
fn intro_lines(readme: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut fenced = false;
    let mut chars = 0;
    for line in readme.lines() {
        if is_fence(line) {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        let t = plain_text(line);
        let t = t.trim_start_matches(['#', '>', '-', '+', ' ']);
        if t.is_empty() {
            continue;
        }
        chars += t.len();
        out.push(t.to_string());
        if out.len() >= MAX_INTRO_LINES || chars > MAX_INTRO_CHARS {
            break;
        }
    }
    out
}

fn squash(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

// ---------------------------------------------------------------------------
// The suggestion
// ---------------------------------------------------------------------------
/// A better name than the repository's own, or `None` when there is nothing better to offer.
///
/// 1. If the name is an abbreviation (or the README's title is), look for the words it stands for in
///    the description and in the first lines of the README.
/// 2. Otherwise use the README's title when it is a short, real name that differs from the current one
///    (not just in capitals).
pub fn suggest_name(repo: &str, title: &str, description: &str, readme: &str) -> Option<String> {
    let current = if title.is_empty() { repo } else { title };
    let heading = readme_title(readme);
    let mut acronyms: Vec<&str> = Vec::new();
    for a in [repo, current, heading.as_deref().unwrap_or("")] {
        if acronym_like(a) && !acronyms.contains(&a) {
            acronyms.push(a);
        }
    }
    if !acronyms.is_empty() {
        let intro = intro_lines(readme);
        for a in acronyms {
            let sources = std::iter::once(description).chain(intro.iter().map(String::as_str));
            for text in sources {
                if let Some(e) = find_expansion(a, text) {
                    let name = clean_name(&e);
                    if !name.is_empty() && name != current {
                        return Some(name);
                    }
                }
            }
        }
    }
    let h = heading?;
    if h == current {
        return None;
    }
    // "my-tool" -> "My Tool" is a real improvement; "Foo" -> "FOO" is not
    if squash(&h) == squash(current) && !h.contains(' ') {
        return None;
    }
    Some(clean_name(&h))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64() {
        assert_eq!(base64_decode("TWFu").unwrap(), b"Man");
        assert_eq!(base64_decode("TWE=").unwrap(), b"Ma");
        assert_eq!(base64_decode("TQ==").unwrap(), b"M");
        assert_eq!(base64_decode("IyBNS1cK\nCg==\n").unwrap(), b"# MKW\n\n"); // GitHub wraps its lines
        assert_eq!(base64_decode("").unwrap(), b"");
        assert!(base64_decode("TW#u").is_none());
    }

    #[test]
    fn titles_in_all_the_usual_shapes() {
        assert_eq!(readme_title("# Mario Kart World\n\ntext"), Some("Mario Kart World".into()));
        // badges, links, emoji, trailing hashes
        assert_eq!(readme_title("# [![CI](https://x/y.svg)](https://x) 🚀 **Cool** [Tool](https://t) #\n"), Some("Cool Tool".into()));
        assert_eq!(readme_title("# Learning C#\n"), Some("Learning C#".into()));
        // setext
        assert_eq!(readme_title("Super Tool\n==========\n\nHello"), Some("Super Tool".into()));
        // html heading with a logo inside
        assert_eq!(readme_title("<div align=\"center\">\n<h1 align=\"center\"><img src=\"logo.png\"> Fancy &amp; Fast</h1>\n</div>"), Some("Fancy & Fast".into()));
        // a heading with only a logo is skipped for the next one
        assert_eq!(readme_title("# ![logo](l.png)\n\n# Real Name\n"), Some("Real Name".into()));
        // code blocks are not headings
        assert_eq!(readme_title("```sh\n# install it\n```\n# Name\n"), Some("Name".into()));
        // generic and sentence-like headings are no names
        assert_eq!(readme_title("# Introduction\n"), None);
        assert_eq!(readme_title("# A tool that tracks the releases of many projects at once\n"), None);
        assert_eq!(readme_title("## Only level two\n"), None);
        assert_eq!(readme_title(""), None);
        // a long title is cut at the tagline
        assert_eq!(readme_title("# Foo Bar - the fastest way to count things in very large files\n"), Some("Foo Bar".into()));
        assert_eq!(readme_title("# MKW: Mario Kart World Decompilation\n"), Some("MKW: Mario Kart World Decompilation".into()));
    }

    #[test]
    fn abbreviations() {
        assert_eq!(find_expansion("MKW", "A decompilation of Mario Kart World for the Switch"), Some("Mario Kart World".into()));
        assert_eq!(find_expansion("mkw", "Mario Kart World (MKW)"), Some("Mario Kart World".into()));
        assert_eq!(find_expansion("MKW", "MKW: Mario Kart World"), Some("Mario Kart World".into()));
        // connecting words are carried along
        assert_eq!(find_expansion("LR", "The Lord of the Rings, remastered"), Some("Lord of the Rings".into()));
        assert_eq!(find_expansion("LOTR", "Lord Of The Rings"), Some("Lord Of The Rings".into()));
        // not capitalised, not in one phrase, wrong letters, not an abbreviation
        assert_eq!(find_expansion("MKW", "mario kart world"), None);
        assert_eq!(find_expansion("MKW", "Mario. Kart World"), None);
        assert_eq!(find_expansion("MKW", "Mario Kart Wii"), Some("Mario Kart Wii".into())); // W matches W: initials are all there is to go by
        assert_eq!(find_expansion("MKW", "Mario Kart Deluxe"), None);
        assert_eq!(find_expansion("M", "Mario"), None);
        assert_eq!(find_expansion("MK8D", "Mario Kart 8 Deluxe"), None);
        assert!(acronym_like("MKW") && acronym_like("mkw") && !acronym_like("mkw-decomp") && !acronym_like("a") && !acronym_like("abcdefghi"));
    }

    #[test]
    fn suggestions() {
        // the case that started it: MKW is Mario Kart World
        assert_eq!(suggest_name("MKW", "MKW", "Decompilation of Mario Kart World", "# MKW\n\nSome text"), Some("Mario Kart World".into()));
        // ... also when only the README says it
        assert_eq!(suggest_name("mkw", "mkw", "", "# mkw\n\nThis project rebuilds Mario Kart World from its binary.\n"), Some("Mario Kart World".into()));
        // ... and when the README title is the abbreviation while the repo has a longer name
        assert_eq!(suggest_name("mkw-decomp", "mkw-decomp", "", "# MKW\n\nThe Mario Kart World decompilation project.\n"), Some("Mario Kart World".into()));
        // a README title is used when the repo name is no abbreviation
        assert_eq!(suggest_name("fancy-tool", "fancy-tool", "", "# Fancy Tool\n"), Some("Fancy Tool".into()));
        assert_eq!(suggest_name("ftool", "ftool", "", "# The Fantastic Tool\n"), Some("The Fantastic Tool".into()));
        // nothing better than what is there
        assert_eq!(suggest_name("foo", "foo", "", "# foo\n"), None);
        assert_eq!(suggest_name("Foo", "Foo", "", "# FOO\n"), None);
        assert_eq!(suggest_name("foo", "foo", "", "# Introduction\n"), None);
        assert_eq!(suggest_name("foo", "foo", "", ""), None);
        // an abbreviation whose words are nowhere to be found falls back to the title, then to nothing
        assert_eq!(suggest_name("ABC", "ABC", "", "# Alpha Tool\n"), Some("Alpha Tool".into()));
        assert_eq!(suggest_name("ABC", "ABC", "just a description", "# ABC\n\nnothing here\n"), None);
        // code blocks are not searched
        assert_eq!(suggest_name("ABC", "ABC", "", "# ABC\n```\nAlpha Beta Charlie\n```\n"), None);
        // the description alone can be enough (other hosts have no README here)
        assert_eq!(suggest_name("mkw", "mkw", "Mario Kart World", ""), Some("Mario Kart World".into()));
    }
}
