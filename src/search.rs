//! Looking for projects to add: the public search of GitHub and of GitLab, through the same `Net`
//! trait as everything else. Whatever a server sends back is treated as untrusted: names are checked,
//! the link is built here from the name (never taken from the answer) and the text is cut and cleaned.

use super::*;

pub const MAX_HITS_PER_HOST: usize = 10;
const MAX_DESCRIPTION: usize = 120;

#[derive(Debug, Clone, PartialEq)]
pub struct SearchHit {
    /// "github.com" or "gitlab.com".
    pub host: &'static str,
    /// "owner/repo" (GitHub) or the full path with groups (GitLab).
    pub name: String,
    pub url: String,
    pub description: String,
    pub stars: i64,
    /// Date of the last activity, "2026-11-23", or empty.
    pub updated: String,
}

/// The words to search for: one line, 2 to 100 characters. `None` when there is nothing to search.
pub fn clean_query(raw: &str) -> Option<String> {
    let spaced: String = raw.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let q = spaced.split_whitespace().collect::<Vec<_>>().join(" ");
    let n = q.chars().count();
    if (2..=100).contains(&n) { Some(q) } else { None }
}

fn segment_ok(s: &str) -> bool {
    !s.is_empty() && s.len() <= 100 && s != "." && s != ".." && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

fn one_line(v: Option<&Value>, max: usize) -> String {
    match v {
        Some(Value::String(s)) => {
            let t: String = s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
            t.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(max).collect()
        }
        _ => String::new(),
    }
}

/// A hit from one item of a server's answer; `None` when the name is not a plain project path.
fn hit_from(host: &'static str, segments: Option<usize>, item: &Value, name_key: &str, stars_key: &str, date_key: &str) -> Option<SearchHit> {
    let name = item.get(name_key)?.as_str()?.trim().to_string();
    let parts: Vec<&str> = name.split('/').collect();
    if parts.len() < 2 || segments.is_some_and(|n| parts.len() != n) || !parts.iter().all(|p| segment_ok(p)) {
        return None;
    }
    Some(SearchHit {
        host,
        url: format!("https://{}/{}", host, name),
        description: one_line(item.get("description"), MAX_DESCRIPTION),
        stars: item.get(stars_key).and_then(|v| v.as_i64()).unwrap_or(0).max(0),
        updated: item.get(date_key).and_then(|v| v.as_str()).map(|s| s.chars().take(10).collect()).unwrap_or_default(),
        name,
    })
}

pub fn search_github(net: &dyn Net, query: &str, token: &str) -> Result<Vec<SearchHit>, GitHubError> {
    let path = format!("/search/repositories?q={}&per_page={}", url_quote(query), MAX_HITS_PER_HOST);
    let d = net.api_get(&path, token)?;
    let items = d.get("items").and_then(|i| i.as_array()).ok_or_else(|| GitHubError::Other(t("GitHub's answer was not what was expected.").into()))?;
    Ok(items.iter().filter_map(|it| hit_from("github.com", Some(2), it, "full_name", "stargazers_count", "pushed_at")).take(MAX_HITS_PER_HOST).collect())
}

pub fn search_gitlab(net: &dyn Net, query: &str) -> Result<Vec<SearchHit>, GitHubError> {
    let url = format!("https://gitlab.com/api/v4/projects?search={}&order_by=similarity&simple=true&per_page={}", url_quote(query), MAX_HITS_PER_HOST);
    let d = net.http_json(&url)?;
    let items = d.as_array().ok_or_else(|| GitHubError::Other(t("GitLab's answer was not what was expected.").into()))?;
    Ok(items.iter().filter_map(|it| hit_from("gitlab.com", None, it, "path_with_namespace", "star_count", "last_activity_at")).take(MAX_HITS_PER_HOST).collect())
}

/// Search both sites. A site that fails does not hide the other one's results: its problem comes
/// back in the second list, ready to show.
pub fn search_projects(net: &dyn Net, query: &str, token: &str) -> (Vec<SearchHit>, Vec<String>) {
    let mut hits = Vec::new();
    let mut problems = Vec::new();
    match search_github(net, query, token) {
        Ok(h) => hits.extend(h),
        Err(e) => problems.push(format!("GitHub: {}", e)),
    }
    match search_gitlab(net, query) {
        Ok(h) => hits.extend(h),
        Err(e) => problems.push(format!("GitLab: {}", e)),
    }
    (hits, problems)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn queries() {
        assert_eq!(clean_query("  nier \t recomp \n"), Some("nier recomp".into()));
        assert_eq!(clean_query("n"), None);
        assert_eq!(clean_query("   "), None);
        assert_eq!(clean_query(&"x".repeat(101)), None);
        assert_eq!(clean_query("nier\nrecomp\u{0}x"), Some("nier recomp x".into()));
    }

    #[test]
    fn items_are_checked_and_cleaned() {
        let ok = json!({"full_name": "a/b", "description": "  Line\none \u{7} two  ", "stargazers_count": 5, "pushed_at": "2026-11-23T10:11:12Z"});
        let h = hit_from("github.com", Some(2), &ok, "full_name", "stargazers_count", "pushed_at").unwrap();
        assert_eq!((h.url.as_str(), h.description.as_str(), h.stars, h.updated.as_str()), ("https://github.com/a/b", "Line one two", 5, "2026-11-23"));
        // the link is built from the name, whatever else the answer says
        let sneaky = json!({"full_name": "a/b", "html_url": "https://evil.example/x"});
        assert_eq!(hit_from("github.com", Some(2), &sneaky, "full_name", "s", "d").unwrap().url, "https://github.com/a/b");
        // names that are no plain project path are dropped
        for bad in ["a", "a/b/c", "a/../b", "a/b c", "/b", "a//b", "a/b?x=1", "https://x/y", ""] {
            assert!(hit_from("github.com", Some(2), &json!({"full_name": bad}), "full_name", "s", "d").is_none(), "{}", bad);
        }
        // GitLab paths may have groups and subgroups
        let g = hit_from("gitlab.com", None, &json!({"path_with_namespace": "grp/sub/proj", "star_count": -3}), "path_with_namespace", "star_count", "d").unwrap();
        assert_eq!((g.url.as_str(), g.stars), ("https://gitlab.com/grp/sub/proj", 0));
        assert!(hit_from("gitlab.com", None, &json!({"path_with_namespace": "single"}), "path_with_namespace", "s", "d").is_none());
        assert!(hit_from("gitlab.com", None, &json!({"nothing": 1}), "path_with_namespace", "s", "d").is_none());
        let long = json!({"full_name": "a/b", "description": "x".repeat(500)});
        assert_eq!(hit_from("github.com", Some(2), &long, "full_name", "s", "d").unwrap().description.chars().count(), MAX_DESCRIPTION);
    }
}
