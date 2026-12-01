use super::*;
use std::cell::{Cell, RefCell};

#[test]
fn parse_repo_cases() {
    let ok = |s: &str| parse_repo(s).map(|(a, b)| format!("{}/{}", a, b));
    assert_eq!(ok("https://github.com/owner/repo"), Some("owner/repo".into()));
    assert_eq!(ok("http://www.github.com/owner/repo/releases/tag/v1"), Some("owner/repo".into()));
    assert_eq!(ok("github.com/o/r.git"), Some("o/r".into()));
    assert_eq!(ok("  owner/repo  "), Some("owner/repo".into()));
    assert_eq!(ok("owner/repo.git"), Some("owner/repo".into()));
    assert_eq!(ok("owner"), None);
    assert_eq!(ok("owner/repo/extra"), None);
    assert_eq!(ok("https://example.com/a/b"), None);
    assert_eq!(ok(""), None);
    assert_eq!(ok("/repo"), None);
}

#[test]
fn url_quote_roundtrip() {
    assert_eq!(url_quote("v1.0/β"), "v1.0%2F%CE%B2");
    assert_eq!(url_unquote("v1.0%2F%CE%B2"), "v1.0/β");
    assert_eq!(url_unquote("100%"), "100%");
    assert_eq!(url_unquote("a%2"), "a%2");
}

const FEED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<feed xmlns="http://www.w3.org/2005/Atom" xml:lang="en-US">
  <id>tag:github.com,2008:https://github.com/o/r/releases</id>
  <title>Release notes from r</title>
  <entry>
    <id>tag:github.com,2008:Repository/123/v1.2.3%2Fx</id>
    <updated>2026-11-17T10:20:30Z</updated>
    <link rel="alternate" type="text/html" href="https://github.com/o/r/releases/tag/v1.2.3%2Fx"/>
    <title>Release &amp; more</title>
    <author><name>someone</name></author>
  </entry>
  <entry><id>tag:github.com,2008:Repository/123/old</id><title>old</title></entry>
</feed>"#;

#[test]
fn feed_parse() {
    let r = parse_feed(FEED, "o", "r").unwrap().unwrap();
    assert_eq!(r.tag, "v1.2.3/x");
    assert_eq!(r.name, "Release & more");
    assert_eq!(r.published_at, "2026-11-17T10:20:30Z");
    assert_eq!(r.url, "https://github.com/o/r/releases/tag/v1.2.3%2Fx");
    assert_eq!(r.id, Id::Str("tag:github.com,2008:Repository/123/v1.2.3%2Fx".into()));
    assert_eq!(r.source, "feed");
    assert!(!r.prerelease);
}

#[test]
fn feed_edge_cases() {
    assert_eq!(parse_feed("<html>nope</html>", "o", "r"), Err(GitHubError::Other("Release feed was not valid XML.".into())));
    assert_eq!(parse_feed("<feed></feed>", "o", "r"), Ok(None));
    // no link: tag comes from the id, url falls back to the releases page
    let r = parse_feed("<feed><entry><id>tag:github.com,2008:Repository/9/v2</id><title>t</title></entry></feed>", "o", "r").unwrap().unwrap();
    assert_eq!(r.tag, "v2");
    assert_eq!(r.url, "https://github.com/o/r/releases");
    // a <feedback> or <entryx> element must not be mistaken for feed/entry
    assert_eq!(parse_feed("<feedback/>", "o", "r").is_err(), true);
    // single-quoted attributes and a non-alternate link first
    let x = "<feed><entry><id>i</id><link rel='self' href='https://github.com/self'/><link href='https://github.com/o/r/releases/tag/t'/></entry></feed>";
    let r = parse_feed(x, "o", "r").unwrap().unwrap();
    assert_eq!(r.url, "https://github.com/o/r/releases/tag/t");
    assert_eq!(r.tag, "t");
}

pub(crate) struct MockNet {
    feed: Result<String, GitHubError>,
    api: RefCell<Vec<(String, Result<Value, GitHubError>)>>,
    pub(crate) calls: RefCell<Vec<String>>,
    rate: Cell<Option<i64>>,
    urls: RefCell<Vec<(String, Result<Value, GitHubError>)>>,
    bytes: RefCell<Vec<(String, Result<Vec<u8>, GitHubError>)>>,
}

impl MockNet {
    pub(crate) fn new(feed: Result<String, GitHubError>) -> Self {
        MockNet { feed, api: RefCell::new(vec![]), calls: RefCell::new(vec![]), rate: Cell::new(None), urls: RefCell::new(vec![]), bytes: RefCell::new(vec![]) }
    }
    /// Answer for a picture address (exact match).
    pub(crate) fn bytes(self, url: &str, r: Result<Vec<u8>, GitHubError>) -> Self {
        self.bytes.borrow_mut().push((url.to_string(), r));
        self
    }
    fn on(self, prefix: &str, r: Result<Value, GitHubError>) -> Self {
        self.api.borrow_mut().push((prefix.to_string(), r));
        self
    }
    /// Answer for a full URL (other hosts), matched by prefix.
    pub(crate) fn url(self, prefix: &str, r: Result<Value, GitHubError>) -> Self {
        self.urls.borrow_mut().push((prefix.to_string(), r));
        self
    }
}

impl Net for MockNet {
    fn api_get(&self, path: &str, _t: &str) -> Result<Value, GitHubError> {
        self.calls.borrow_mut().push(path.to_string());
        for (p, r) in self.api.borrow().iter() {
            if path.starts_with(p.as_str()) {
                return r.clone();
            }
        }
        Err(GitHubError::not_found())
    }
    fn feed_get(&self, _o: &str, _r: &str) -> Result<String, GitHubError> {
        self.calls.borrow_mut().push("feed".into());
        self.feed.clone()
    }
    fn http_json(&self, url: &str) -> Result<Value, GitHubError> {
        self.calls.borrow_mut().push(url.to_string());
        for (p, r) in self.urls.borrow().iter() {
            if url.to_lowercase().starts_with(&p.to_lowercase()) { // real servers match names case-insensitively
                return r.clone();
            }
        }
        Err(GitHubError::not_found())
    }
    fn http_json_auth(&self, url: &str, _bearer: &str) -> Result<Value, GitHubError> {
        self.http_json(url)
    }
    fn http_bytes(&self, url: &str, _max: usize) -> Result<Vec<u8>, GitHubError> {
        self.calls.borrow_mut().push(url.to_string());
        for (u, r) in self.bytes.borrow().iter() {
            if u == url {
                return r.clone();
            }
        }
        Err(GitHubError::not_found())
    }
    fn rate_remaining(&self) -> Option<i64> {
        self.rate.get()
    }
}

#[test]
fn get_latest_prefers_feed() {
    let net = MockNet::new(Ok(FEED.into()));
    let r = get_latest(&net, "o", "r", "", true).unwrap().unwrap();
    assert_eq!(r.source, "feed");
    assert_eq!(net.calls.borrow().as_slice(), ["feed"]);
}

#[test]
fn get_latest_falls_back_to_api_then_tags() {
    // feed 404 -> releases list (draft skipped)
    let rel = json!([{"id": 1, "draft": true, "tag_name": "d"}, {"id": 7, "tag_name": "v9", "name": "Nine", "published_at": "2026-01-02T00:00:00Z", "html_url": "https://github.com/o/r/releases/tag/v9", "prerelease": true}]);
    let net = MockNet::new(Err(GitHubError::not_found())).on("/repos/o/r/releases?", Ok(rel));
    let r = get_latest(&net, "o", "r", "", true).unwrap().unwrap();
    assert_eq!((r.id.clone(), r.tag.as_str(), r.prerelease, r.source.as_str()), (Id::Int(7), "v9", true, "release"));
    // nothing but tags
    let net = MockNet::new(Ok("<feed></feed>".into())).on("/repos/o/r/tags", Ok(json!([{"name": "v0/1", "commit": {"sha": "abc"}}])));
    let r = get_latest(&net, "o", "r", "", true).unwrap().unwrap();
    assert_eq!((r.source.as_str(), r.id.clone(), r.url.as_str()), ("tag", Id::Str("abc".into()), "https://github.com/o/r/releases/tag/v0%2F1"));
    // nothing at all
    let net = MockNet::new(Ok("<feed></feed>".into()));
    assert_eq!(get_latest(&net, "o", "r", "", true), Ok(None));
}

#[test]
fn stable_only_uses_api_latest_then_falls_through() {
    let net = MockNet::new(Ok(FEED.into())).on("/repos/o/r/releases/latest", Ok(json!({"id": 5, "tag_name": "v5", "html_url": "https://github.com/o/r/releases/tag/v5"})));
    let r = get_latest(&net, "o", "r", "", false).unwrap().unwrap();
    assert_eq!(r.tag, "v5");
    assert!(!net.calls.borrow().contains(&"feed".to_string()));
    // rate limit is passed on, not swallowed
    let net = MockNet::new(Ok(FEED.into())).on("/repos/o/r/releases/latest", Err(GitHubError::RateLimit("limit".into())));
    assert_eq!(get_latest(&net, "o", "r", "", false), Err(GitHubError::RateLimit("limit".into())));
}

fn proj(owner: &str, repo: &str) -> Project {
    normalize_project(&json!({"owner": owner, "repo": repo})).unwrap()
}

fn rel(id: i64, tag: &str, date: &str) -> Release {
    Release { id: Id::Int(id), tag: tag.into(), name: String::new(), published_at: date.into(), url: String::new(), prerelease: false, source: "release".into() }
}

#[test]
fn update_detection_and_apply_result() {
    let mut p = proj("o", "r");
    p.fmt = Some(2);
    p.latest = Some(rel(1, "v1", "2026-01-01"));
    p.seen_id = Some(Id::Int(1));
    p.seen_tag = Some("v1".into());
    assert!(!has_update(&p));
    assert_eq!(status_text(&p), "Up to date");
    apply_result(&mut p, Some(rel(2, "v2", "2026-02-01")), None, "2026-11-19T10:00:00");
    assert!(has_update(&p));
    assert_eq!(status_text(&p), "Update available: v1 -> v2");
    // same tag, different id scheme (API id vs feed id): acknowledgement is carried over, no false update
    p.seen_id = Some(Id::Int(2));
    p.seen_tag = Some("v2".into());
    apply_result(&mut p, Some(Release { id: Id::Str("feed:2".into()), ..rel(0, "v2", "x") }), None, "n");
    assert!(!has_update(&p));
    // an error keeps the old data
    apply_result(&mut p, None, Some("Network error".into()), "n2");
    assert_eq!(status_text(&p), "Error: Network error");
    assert!(p.latest.is_some());
    // old-format entry that found nothing before: baseline instead of a false update
    let mut q = proj("o", "q");
    apply_result(&mut q, Some(rel(9, "v9", "")), None, "n");
    assert!(!has_update(&q));
    assert_eq!(q.fmt, Some(2));
    // no releases
    let z = proj("o", "z");
    assert_eq!(status_text(&z), "No releases published");
}

#[test]
fn normalize_rejects_and_cleans_input() {
    assert!(normalize_project(&json!({"owner": "a b", "repo": "r"})).is_none());
    assert!(normalize_project(&json!({"owner": "a", "repo": "../x"})).is_none());
    assert!(normalize_project(&json!(42)).is_none());
    let p = normalize_project(&json!({
        "owner": "o", "repo": "r", "html_url": "javascript:alert(1)", "custom_name": "  My   name \n here ",
        "latest": {"id": true, "tag": "v1", "url": "file:///etc/passwd", "source": "weird"}, "seen_id": 3.5, "fmt": 7
    })).unwrap();
    assert_eq!(p.html_url, "https://github.com/o/r");
    assert_eq!(p.custom_name.as_deref(), Some("My name here"));
    assert_eq!(display_name(&p), "My name here");
    let l = p.latest.unwrap();
    assert_eq!((l.id, l.url.as_str(), l.source.as_str()), (Id::Str("v1".into()), "https://github.com/o/r/releases", "release"));
    assert_eq!((p.seen_id, p.fmt), (None, None));
    // plain strings
    assert_eq!(normalize_project(&json!("https://github.com/a/b")).unwrap().repo, "b");
    // long custom name is cut
    let long = "x".repeat(200);
    assert_eq!(clean_name(&long).chars().count(), MAX_CUSTOM_NAME);
}

#[test]
fn import_merge_export() {
    let raw = json!({"projects": [{"owner": "A", "repo": "one"}, "a/ONE", {"owner": "bad name", "repo": "x"}, "b/two", 5]});
    let (list, skipped) = parse_import(&raw).unwrap();
    assert_eq!((list.len(), skipped), (2, 3));
    assert!(parse_import(&json!({"projects": "x"})).is_none());
    assert!(parse_import(&json!("x")).is_none());
    assert_eq!(parse_import(&json!(["x/y", "z/w"])).unwrap().0.len(), 2);
    // the cap
    let many: Vec<Value> = (0..600).map(|i| json!(format!("o/r{}", i))).collect();
    let (l, s) = parse_import(&Value::Array(many)).unwrap();
    assert_eq!((l.len(), s), (500, 100));
    // merge never overwrites an existing repo (so custom names of new files are not applied to existing entries)
    let mut mine = vec![proj("a", "one")];
    let mut theirs = proj("A", "One");
    theirs.custom_name = Some("Renamed".into());
    assert_eq!(merge_projects(&mut mine, vec![theirs, proj("c", "three")]), 1);
    assert_eq!(mine.len(), 2);
    assert_eq!(mine[0].custom_name, None);
    // export has no token
    let e = build_export(&mine, "2026-11-19T10:00:00").to_string();
    assert!(!e.contains("token") && e.contains("\"format\":2"));
}

#[test]
fn json_file_is_compatible_with_the_python_version() {
    let mut p = proj("o", "r");
    p.latest = Some(Release { url: "https://github.com/o/r/releases/tag/v1".into(), ..rel(5, "v1", "2026-01-01T00:00:00Z") });
    p.seen_id = Some(Id::Int(5));
    let d = Data { settings: Settings { theme: "dark".into(), ..Settings::default() }, projects: vec![p.clone()] };
    let text = data_to_json(&d);
    // key order and shape as written by the Python version
    let keys: Vec<&str> = ["\"owner\"", "\"repo\"", "\"title\"", "\"description\"", "\"html_url\"", "\"include_prereleases\"", "\"fmt\"", "\"latest\"", "\"seen_id\"", "\"seen_tag\"", "\"last_checked\"", "\"error\""].to_vec();
    let pos: Vec<usize> = keys.iter().map(|k| text.find(k).unwrap()).collect();
    assert!(pos.windows(2).all(|w| w[0] < w[1]), "{}", text);
    assert!(!text.contains("custom_name"));
    assert!(text.contains("\"fmt\": null") && text.contains("\"id\": 5") && text.contains("\"sort_asc\": true"));
    let back = parse_data(&text).unwrap();
    assert_eq!(back.projects, d.projects);
    assert_eq!(back.settings.theme, "dark");
    // a file as written by the Python app (BOM, ids as ints and strings, fmt 2)
    let py = "\u{feff}{\"settings\": {\"token\": \"t\", \"check_on_launch\": true, \"theme\": \"light\", \"sort_col\": \"published\", \"sort_asc\": false}, \"projects\": [{\"owner\": \"x\", \"repo\": \"y\", \"title\": \"Y\", \"description\": \"d\", \"html_url\": \"https://github.com/x/y\", \"include_prereleases\": true, \"fmt\": 2, \"latest\": {\"id\": \"tag:github.com,2008:Repository/1/v1\", \"tag\": \"v1\", \"name\": \"n\", \"published_at\": \"2026-11-17T00:00:00Z\", \"url\": \"https://github.com/x/y/releases/tag/v1\", \"prerelease\": false, \"source\": \"feed\"}, \"seen_id\": \"tag:github.com,2008:Repository/1/v1\", \"seen_tag\": \"v1\", \"last_checked\": \"2026-11-18T14:45:00\", \"error\": null}]}";
    let d = parse_data(py).unwrap();
    assert_eq!((d.settings.token.as_str(), d.settings.check_on_launch, d.settings.sort_col.as_str(), d.settings.sort_asc), ("t", true, "published", false));
    assert_eq!(d.projects.len(), 1);
    assert!(!has_update(&d.projects[0]));
    // broken files are rejected so the caller can keep a .bak
    assert!(parse_data("{not json").is_none());
    assert!(parse_data("[1,2]").is_none());
    assert!(parse_data("{\"projects\": 5}").is_none());
}

#[test]
fn sorting_rules() {
    let mut a = proj("o", "alpha");
    let mut b = proj("o", "Bravo");
    let mut c = proj("o", "charlie");
    let d = proj("o", "delta"); // no releases
    a.latest = Some(rel(1, "v1", "2026-03-01"));
    a.seen_id = Some(Id::Int(1));
    b.latest = Some(rel(2, "v2", "2026-05-01")); // update (seen_id None)
    c.latest = Some(rel(3, "v3", "2026-04-01"));
    c.seen_id = Some(Id::Int(3));
    c.error = Some("boom".into());
    let v = vec![a, b, c, d];
    let names = |o: Vec<usize>| o.into_iter().map(|i| v[i].repo.clone()).collect::<Vec<_>>();
    assert_eq!(names(sort_order(&v, "name", true)), ["alpha", "Bravo", "charlie", "delta"]);
    assert_eq!(names(sort_order(&v, "name", false)), ["delta", "charlie", "Bravo", "alpha"]);
    assert_eq!(names(sort_order(&v, "published", false)), ["Bravo", "charlie", "alpha", "delta"]); // undated last
    assert_eq!(names(sort_order(&v, "published", true)), ["alpha", "charlie", "Bravo", "delta"]);
    assert_eq!(names(sort_order(&v, "status", true)), ["Bravo", "charlie", "delta", "alpha"]); // update, error, none, up to date
    assert_eq!(names(sort_order(&v, "status", false)), ["alpha", "delta", "charlie", "Bravo"]);
    assert_eq!(names(sort_order(&v, "", true))[0], "Bravo"); // default: updates first
}

#[test]
fn labels() {
    let mut p = proj("o", "r");
    assert_eq!((release_label(&p).as_str(), published_label(&p).as_str(), checked_label(&p).as_str()), ("-", "-", "never"));
    p.last_checked = "2026-11-18T14:45:09".into();
    assert_eq!(checked_label(&p), "2026-11-18 14:45");
    let mut r = rel(1, "v1", "2026-11-17T01:02:03Z");
    r.prerelease = true;
    p.latest = Some(r.clone());
    assert_eq!((release_label(&p).as_str(), published_label(&p).as_str()), ("v1 (pre-release)", "2026-11-17"));
    r.source = "tag".into();
    p.latest = Some(r);
    assert_eq!(release_label(&p), "v1 (tag)");
}

#[test]
fn column_layout_fills_the_width() {
    for avail in [700, 1000, 1066, 1200, 1400, 1900] {
        let w = layout_columns(&COL_BASE, &COL_MIN, avail);
        assert_eq!(w.len(), 6);
        assert!(w.iter().zip(COL_MIN).all(|(&a, m)| a >= m), "{:?}", w);
        if avail >= COL_MIN.iter().sum::<i32>() {
            assert_eq!(w.iter().sum::<i32>(), avail, "avail {} -> {:?}", avail, w);
        }
    }
    let w = layout_columns(&COL_BASE, &COL_MIN, 1185); // preferred total
    assert_eq!(w, COL_BASE.to_vec());
}

#[test]
fn rename_rules() {
    let mut p = proj("o", "repo");
    assert_eq!(apply_rename(&mut p, "  My  App "), Some("Renamed to My App.".into()));
    assert_eq!(apply_rename(&mut p, "My App"), None);
    assert_eq!(apply_rename(&mut p, "repo"), Some("Name reset to repo.".into()));
    assert_eq!(p.custom_name, None);
    assert_eq!(apply_rename(&mut p, ""), None);
}


// ----- other hosts: GitLab, Gitea / Forgejo, self-hosted -----
fn segs(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

#[test]
fn parse_project_ref_cases() {
    let pr = |t: &str| parse_project_ref(t).map(|r| (r.host, r.kind, r.segs));
    let t = |h: &str, k: Option<&str>, v: &[&str]| Some((h.to_string(), k.map(String::from), segs(v)));
    assert_eq!(pr("owner/repo"), t("", None, &["owner", "repo"]));
    assert_eq!(pr("https://github.com/o/r/releases"), t("", None, &["o", "r"]));
    assert_eq!(pr("https://codeberg.org/forgejo/forgejo/releases/tag/v1"), t("codeberg.org", Some("gitea"), &["forgejo", "forgejo"]));
    assert_eq!(pr("codeberg.org/o/r.git"), t("codeberg.org", Some("gitea"), &["o", "r"]));
    assert_eq!(pr("https://gitlab.com/gitlab-org/cli/-/releases"), t("gitlab.com", Some("gitlab"), &["gitlab-org", "cli"]));
    assert_eq!(pr("https://gitlab.com/a/b/c/-/tags"), t("gitlab.com", Some("gitlab"), &["a", "b", "c"]));
    assert_eq!(pr("https://git.example.org/o/r"), t("git.example.org", None, &["o", "r"]));
    assert_eq!(pr("http://10.0.0.5:3000/o/r"), t("http://10.0.0.5:3000", None, &["o", "r"]));
    assert_eq!(pr("HTTPS://Codeberg.ORG/O/R?tab=x#y"), t("codeberg.org", Some("gitea"), &["O", "R"]));
    assert_eq!(pr("https://user:pw@codeberg.org/o/r"), None);
    assert_eq!(pr("https://codeberg.org/onlyowner"), None);
    assert_eq!(pr("https://github.com/onlyowner"), None);
    assert_eq!(pr("https://codeberg.org/o/../x"), None);
    assert_eq!(pr("hello"), None);
    assert_eq!(pr(""), None);
    assert_eq!(pr("bad host.org/o/r"), None);
}

#[test]
fn keys_labels_and_pages() {
    let gh = proj("O", "R");
    assert_eq!((project_key(&gh).as_str(), repo_label(&gh).as_str()), ("o/r", "O/R"));
    let cb = normalize_project(&json!({"owner": "O", "repo": "R", "host": "Codeberg.org", "kind": "gitea"})).unwrap();
    assert_eq!((project_key(&cb).as_str(), repo_label(&cb).as_str()), ("codeberg.org/o/r", "codeberg.org/O/R"));
    assert_eq!(release_page(&cb), "https://codeberg.org/O/R/releases");
    let gl = normalize_project(&json!({"owner": "g/s", "repo": "p", "host": "gitlab.com", "kind": "gitlab"})).unwrap();
    assert_eq!(release_page(&gl), "https://gitlab.com/g/s/p/-/releases");
    assert_eq!(repo_page(&gl), "https://gitlab.com/g/s/p");
    let lan = normalize_project(&json!({"owner": "o", "repo": "r", "host": "http://10.0.0.5:3000", "kind": "gitea"})).unwrap();
    assert_eq!((project_key(&lan).as_str(), project_base(&lan).as_str()), ("10.0.0.5:3000/o/r", "http://10.0.0.5:3000"));
}

fn gitea_net() -> MockNet {
    MockNet::new(Err(GitHubError::not_found()))
        .url("http://h:1/api/v1/repos/own/proj/releases", Ok(json!([
            {"id": 90, "tag_name": "v3.0.0-rc1", "name": "RC", "draft": false, "prerelease": true, "published_at": "2026-11-20T10:00:00Z", "html_url": "http://h:1/own/proj/releases/tag/v3.0.0-rc1"},
            {"id": 80, "tag_name": "v2.9.0", "name": "Stable", "draft": false, "prerelease": false, "published_at": "2026-11-10T10:00:00Z", "html_url": "http://evil.example/x"},
            {"id": 99, "tag_name": "v9-draft", "draft": true, "published_at": "2026-11-21T10:00:00Z"}
        ])))
        .url("http://h:1/api/v1/repos/own/proj", Ok(json!({"full_name": "Own/Proj", "name": "Proj", "description": "d", "html_url": "http://h:1/Own/Proj"})))
        .url("http://h:1/api/v1/repos/own/tagsonly/releases", Ok(json!([])))
        .url("http://h:1/api/v1/repos/own/tagsonly", Ok(json!({"full_name": "own/tagsonly", "name": "tagsonly"})))
        .url("http://h:1/api/v4/projects/grp%2Fsub%2Fapp/releases", Ok(json!([
            {"tag_name": "v9.9.9", "released_at": "2099-01-01T00:00:00Z", "upcoming_release": true, "_links": {"self": "http://evil.example/x"}},
            {"tag_name": "v1.4.0", "name": "One four", "released_at": "2026-11-15T08:00:00Z", "upcoming_release": false, "_links": {"self": "http://h:1/grp/sub/app/-/releases/v1.4.0"}}
        ])))
        .url("http://h:1/api/v4/projects/grp%2Fsub%2Fapp", Ok(json!({"path_with_namespace": "grp/sub/app", "name": "App", "description": "gl", "web_url": "http://h:1/grp/sub/app"})))
        .url("http://h:1/api/v4/projects/grp%2Fpriv", Err(GitHubError::Other("The server asks for a sign-in (HTTP 401).".into())))
}

#[test]
fn resolve_gitea_forgejo_detected_on_unknown_host() {
    let net = gitea_net();
    let (info, l) = resolve_project(&net, "http://h:1", None, &segs(&["own", "proj"]), true).unwrap();
    assert_eq!((info.owner.as_str(), info.repo.as_str(), info.kind.as_deref(), info.host.as_deref()), ("Own", "Proj", Some("gitea"), Some("http://h:1")));
    assert_eq!((l.tag.as_str(), l.prerelease, l.id.clone()), ("v3.0.0-rc1", true, Id::Int(90)));
    let (_, stable) = resolve_project(&net, "http://h:1", None, &segs(&["own", "proj"]), false).unwrap();
    assert_eq!(stable.tag, "v2.9.0");
    assert_eq!(stable.url, "http://h:1/Own/Proj/releases/tag/v2.9.0"); // foreign link replaced by the host's own page
}

#[test]
fn resolve_gitlab_with_subgroup() {
    let net = gitea_net();
    let (info, l) = resolve_project(&net, "http://h:1", None, &segs(&["grp", "sub", "app"]), true).unwrap();
    assert_eq!((info.owner.as_str(), info.repo.as_str(), info.kind.as_deref()), ("grp/sub", "app", Some("gitlab")));
    assert_eq!((l.tag.as_str(), l.id.clone(), l.url.as_str()), ("v1.4.0", Id::Str("v1.4.0".into()), "http://h:1/grp/sub/app/-/releases/v1.4.0"));
}

#[test]
fn resolve_rejects_tags_only_missing_private_unreachable() {
    let net = gitea_net();
    assert!(matches!(resolve_project(&net, "http://h:1", Some("gitea"), &segs(&["own", "tagsonly"]), true), Err(GitHubError::NoReleases(m)) if m.contains("no official releases")));
    assert!(matches!(resolve_project(&net, "http://h:1", None, &segs(&["nope", "missing"]), true), Err(GitHubError::NotFound(m)) if m.contains("Could not find")));
    assert!(matches!(resolve_project(&net, "http://h:1", Some("gitlab"), &segs(&["grp", "priv"]), true), Err(GitHubError::Other(m)) if m.contains("sign-in")));
    let down = MockNet::new(Err(GitHubError::not_found())).url("http://h:1/", Err(GitHubError::Network("down".into())));
    assert!(matches!(resolve_project(&down, "http://h:1", None, &segs(&["a", "b"]), true), Err(GitHubError::Network(_))));
    assert_eq!(down.calls.borrow().len(), 1, "an unreachable server is probed once, not once per kind");
}

#[test]
fn check_path_uses_no_token_and_handles_lost_releases() {
    let net = gitea_net();
    let l = fetch_latest_for(&net, "http://h:1", Some("gitea"), "Own", "Proj", "SECRET", true).unwrap().unwrap();
    assert_eq!(l.tag, "v3.0.0-rc1");
    assert!(net.calls.borrow().iter().all(|c| !c.contains("SECRET")));
    assert_eq!(fetch_latest_for(&net, "http://h:1", Some("gitea"), "own", "tagsonly", "", true), Ok(None));
}

#[test]
fn other_host_projects_storage_and_compat() {
    let gh = proj("o", "r");
    let gj = serde_json::to_string(&gh).unwrap();
    assert!(!gj.contains("\"host\"") && !gj.contains("\"kind\""), "GitHub projects must serialize exactly as before");
    assert!(gj.starts_with("{\"owner\":\"o\",\"repo\":\"r\",\"title\":"), "{}", gj);
    let n = normalize_project(&json!({"owner": "grp/sub", "repo": "app", "host": "GitLab.com", "kind": "gitlab", "html_url": "https://evil.example/x",
        "latest": {"id": "v1", "tag": "v1", "url": "https://evil.example/y", "published_at": "2026-01-01"}, "fmt": 2})).unwrap();
    assert_eq!((n.host.as_deref(), n.html_url.as_str()), (Some("gitlab.com"), "https://gitlab.com/grp/sub/app"));
    assert_eq!(n.latest.as_ref().unwrap().url, "https://gitlab.com/grp/sub/app/-/releases");
    let nj = serde_json::to_string(&n).unwrap();
    assert!(nj.starts_with("{\"owner\":\"grp/sub\",\"repo\":\"app\",\"host\":\"gitlab.com\",\"kind\":\"gitlab\",\"title\":"), "{}", nj);
    assert!(normalize_project(&json!({"owner": "o", "repo": "r", "host": "github.com", "kind": "gitea"})).unwrap().host.is_none());
    for bad in [json!({"owner": "a/b", "repo": "r"}), json!({"owner": "o", "repo": "r", "host": "x.org"}), json!({"owner": "o", "repo": "r", "host": "x.org", "kind": "svn"}),
        json!({"owner": "o", "repo": "r", "host": "bad host", "kind": "gitea"}), json!({"owner": "o/../x", "repo": "r", "host": "x.org", "kind": "gitea"})] {
        assert!(normalize_project(&bad).is_none(), "{}", bad);
    }
    assert_eq!(normalize_project(&json!("https://codeberg.org/o/r")).unwrap().host.as_deref(), Some("codeberg.org"));
    assert!(normalize_project(&json!("https://git.example.org/o/r")).is_none());
    let raw = json!({"projects": [n.clone(), gh.clone(), "owner/x", "https://git.example.org/o/r", "garbage"]});
    let (imp, skipped) = parse_import(&raw).unwrap();
    assert_eq!((imp.len(), skipped), (3, 2));
    let (again, _) = parse_import(&build_export(&imp, "2026-11-22T00:00:00")).unwrap();
    assert_eq!(again.iter().map(project_key).collect::<Vec<_>>(), imp.iter().map(project_key).collect::<Vec<_>>());
}

#[test]
fn readme_is_fetched_decoded_and_never_an_error() {
    let content = "IyBNS1cKClRoaXMgcHJvamVjdCByZWJ1aWxkcyBNYXJpbyBLYXJ0IFdvcmxk\nIGZyb20gaXRzIGJpbmFyeS4K";
    let net = MockNet::new(Err(GitHubError::not_found())).on("/repos/o/mkw/readme", Ok(json!({"encoding": "base64", "content": content})));
    let text = fetch_readme(&net, "o", "mkw", "").unwrap();
    assert!(text.starts_with("# MKW"));
    assert_eq!(net.calls.borrow().as_slice(), ["/repos/o/mkw/readme"]);
    // the whole chain: README -> name
    assert_eq!(suggest_name("MKW", "MKW", "", &text), Some("Mario Kart World".into()));
    // no README, rate limit, odd encodings: just no text
    assert_eq!(fetch_readme(&net, "o", "other", ""), None);
    let limited = MockNet::new(Err(GitHubError::not_found())).on("/repos/o/r/readme", Err(GitHubError::RateLimit("limit".into())));
    assert_eq!(fetch_readme(&limited, "o", "r", ""), None);
    let odd = MockNet::new(Err(GitHubError::not_found())).on("/repos/o/r/readme", Ok(json!({"encoding": "none", "content": "x"})));
    assert_eq!(fetch_readme(&odd, "o", "r", ""), None);
}

#[test]
fn search_covers_both_sites_and_one_failing_does_not_hide_the_other() {
    let gh = json!({"total_count": 2, "items": [
        {"full_name": "techman771/nier-recomp", "description": "Static recompilation of NieR (Xbox 360)", "stargazers_count": 1, "pushed_at": "2026-11-22T01:02:03Z"},
        {"full_name": "IamWilmar/nier-recomp", "description": null, "stargazers_count": 3, "pushed_at": "2026-11-23T00:00:00Z", "html_url": "https://evil.example/x"},
        {"full_name": "not a repo"}
    ]});
    let gl = json!([{"path_with_namespace": "someone/sub/nier-tools", "description": "Tools", "star_count": 2, "last_activity_at": "2026-11-20T10:00:00.000Z"}]);
    let gh_path = "/search/repositories?q=nier%20recomp&per_page=10";
    let gl_url = "https://gitlab.com/api/v4/projects?search=nier%20recomp&order_by=similarity";
    let net = MockNet::new(Err(GitHubError::not_found())).on(gh_path, Ok(gh.clone())).url(gl_url, Ok(gl));
    let (hits, problems) = search_projects(&net, "nier recomp", "tok");
    assert!(problems.is_empty());
    let urls: Vec<&str> = hits.iter().map(|h| h.url.as_str()).collect();
    assert_eq!(urls, ["https://github.com/techman771/nier-recomp", "https://github.com/IamWilmar/nier-recomp", "https://gitlab.com/someone/sub/nier-tools"]);
    assert_eq!((hits[0].stars, hits[0].updated.as_str(), hits[1].description.as_str()), (1, "2026-11-22", ""));
    // the words are percent-encoded, so nothing in them can change the request
    let net = MockNet::new(Err(GitHubError::not_found()));
    let _ = search_projects(&net, "a&b=c #d", "");
    assert!(net.calls.borrow().iter().all(|c| !c.contains(' ') && !c.contains('#') && c.matches('&').count() <= 3));

    // GitLab unreachable: GitHub's results stay, the problem is reported
    let net = MockNet::new(Err(GitHubError::not_found())).on(gh_path, Ok(gh)).url("https://gitlab.com/", Err(GitHubError::Other("No connection.".into())));
    let (hits, problems) = search_projects(&net, "nier recomp", "");
    assert_eq!(hits.len(), 2);
    assert_eq!(problems.len(), 1);
    assert!(problems[0].starts_with("GitLab: "));
    // both failing: no hits, two problems; an odd answer is an error, not a crash
    let net = MockNet::new(Err(GitHubError::not_found())).on("/search", Err(GitHubError::RateLimit("Rate limit reached.".into()))).url("https://gitlab.com/", Ok(json!({"message": "oops"})));
    let (hits, problems) = search_projects(&net, "nier", "");
    assert!(hits.is_empty());
    assert_eq!(problems.len(), 2);
    assert!(problems[0].starts_with("GitHub: ") && problems[1].starts_with("GitLab: "));
}

#[test]
fn the_app_names_itself_to_servers() {
    assert_eq!(APP_NAME, "KZ Release Tracker");
    assert_eq!(user_agent(), format!("KZReleaseTracker/{}", APP_VERSION));
    assert!(!user_agent().contains(' ') && user_agent().is_ascii());
    // credits shown in the About window: the author and both projects this app is built on
    assert!(UPSTREAM_AUTHOR_URL.ends_with(UPSTREAM_AUTHOR));
    assert!(UPSTREAM_RUST_URL.starts_with(UPSTREAM_AUTHOR_URL) && UPSTREAM_PYTHON_URL.starts_with(UPSTREAM_AUTHOR_URL));
    assert!(UPSTREAM_RUST_URL.starts_with("https://github.com/") && UPSTREAM_RUST_URL != UPSTREAM_PYTHON_URL);
}

#[test]
fn language_setting_is_saved_and_checked() {
    let d = Data { settings: Settings { language: "it".into(), theme: "neon".into(), ..Settings::default() }, projects: vec![] };
    let back = parse_data(&data_to_json(&d)).unwrap();
    assert_eq!((back.settings.language.as_str(), back.settings.theme.as_str()), ("it", "neon"));
    // nothing chosen: the key is not even written, and the language of Windows decides
    let none = data_to_json(&Data::default());
    assert!(!none.contains("language"));
    assert_eq!(parse_data(&none).unwrap().settings.language, "");
    // an unknown code is dropped; capitals and spaces are forgiven
    assert_eq!(parse_data("{\"settings\": {\"language\": \"xx\"}, \"projects\": []}").unwrap().settings.language, "");
    assert_eq!(parse_data("{\"settings\": {\"language\": \" ES \"}, \"projects\": []}").unwrap().settings.language, "es");
}

#[test]
fn texts_with_values_follow_the_language() {
    use crate::i18n::{format_in, Lang};
    let list = |l| format_in(l, "Moved {} to {}.", &[&"3 projects", &"Games"]);
    assert_eq!(list(Lang::En), "Moved 3 projects to Games.");
    assert_eq!(list(Lang::It), "Spostati in Games: 3 projects.");
    assert_eq!(list(Lang::Es), "Movidos a Games: 3 projects.");
    assert_eq!(format_in(Lang::It, "Up to date", &[]), "Aggiornato");
    assert_eq!(format_in(Lang::Es, "Update available: {} -> {}", &[&"v1", &"v2"]), "Actualización disponible: v1 -> v2");
    // a text without a translation stays English
    assert_eq!(format_in(Lang::It, "Not translated {}", &[&1]), "Not translated 1");
}

#[test]
fn version_comparison() {
    assert!(version_newer("v3.5.0", "3.4.0"));
    assert!(version_newer("3.4.1", "3.4.0"));
    assert!(version_newer("v4", "3.9.9"));
    assert!(version_newer("v3.10.0", "3.9.0"));
    assert!(!version_newer("v3.4.0", "3.4.0"));
    assert!(!version_newer("v3.3.9", "3.4.0"));
    assert!(!version_newer("3.4", "3.4.0"));
    assert!(!version_newer("nightly", "3.4.0"));
    assert!(!version_newer("v3.5.0", "dev"));
}

#[test]
fn app_update_only_when_newer() {
    let newer = FEED.replace("v1.2.3%2Fx", "v99.0.0");
    let net = MockNet::new(Ok(newer.clone()));
    let r = newer_app_release(&net, "3.4.0").unwrap().unwrap();
    assert_eq!(r.tag, "v99.0.0");
    assert!(newer_app_release(&net, "99.0.0").unwrap().is_none());
    let odd = MockNet::new(Ok(FEED.to_string())); // tag "v1.2.3/x" is older than 3.4.0
    assert!(newer_app_release(&odd, "3.4.0").unwrap().is_none());
}

#[test]
fn app_update_settings_roundtrip() {
    let d = parse_data("{\"settings\": {\"no_app_update_check\": true, \"app_update_checked\": \"2026-11-28\", \"app_update_told\": \"v3.5.0\"}}").unwrap();
    assert!(d.settings.no_app_update_check);
    assert_eq!((d.settings.app_update_checked.as_str(), d.settings.app_update_told.as_str()), ("2026-11-28", "v3.5.0"));
    let fresh = parse_data("{}").unwrap();
    assert!(!fresh.settings.no_app_update_check); // old files: the check is on
    let text = serde_json::to_string(&fresh).unwrap();
    assert!(!text.contains("app_update"));
}

#[test]
fn notes_folder_names_are_safe() {
    assert_eq!(folder_name("Super Stardust HD (PS3) - project-stardust"), "Super Stardust HD (PS3) - project-stardust");
    assert_eq!(folder_name("a/b:c*d?"), "a b c d");
    assert_eq!(folder_name("name. "), "name");
    assert_eq!(folder_name("CON"), "project CON");
    assert_eq!(folder_name("lpt1.txt"), "project lpt1.txt");
    assert_eq!(folder_name("???"), "project");
    assert!(folder_name(&"x".repeat(300)).chars().count() <= 80);
}

#[test]
fn notes_are_saved_with_the_readme() {
    let dir = std::env::temp_dir().join(format!("kz-notes-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let readme = "# Hello\nbody";
    let b64 = {
        const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut o = String::new();
        for c in readme.as_bytes().chunks(3) {
            let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
            for i in 0..4 {
                if i <= c.len() { o.push(A[(n >> (18 - 6 * i) & 63) as usize] as char) } else { o.push('=') }
            }
        }
        o
    };
    let net = MockNet::new(Err(GitHubError::not_found())).on("/repos/o/r/readme", Ok(json!({"encoding": "base64", "content": b64})));
    let mut p = proj("o", "r");
    p.custom_name = Some("My: Game".into());
    p.latest = Some(rel(1, "v1.0", "2026-12-01T10:00:00Z"));
    let s = save_notes(&net, &dir, &p, "").unwrap();
    assert!(s.readme);
    assert_eq!(s.folder, dir.join("My Game"));
    assert_eq!(std::fs::read_to_string(s.folder.join("README.md")).unwrap(), readme);
    let info = std::fs::read_to_string(s.folder.join("RELEASE.txt")).unwrap();
    assert!(info.contains("v1.0") && info.contains("2026-12-01"));
    // no README (or another host): the release info alone
    let mut q = proj("o", "r2");
    q.host = Some("codeberg.org".into());
    let s2 = save_notes(&net, &dir, &q, "").unwrap();
    assert!(!s2.readme && s2.folder.join("RELEASE.txt").is_file() && !s2.folder.join("README.md").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cover_popup_setting_roundtrip() {
    let d = parse_data("{\"settings\": {\"no_cover_popup\": true}}").unwrap();
    assert!(d.settings.no_cover_popup);
    assert!(!parse_data("{}").unwrap().settings.no_cover_popup);
    assert!(!serde_json::to_string(&parse_data("{}").unwrap()).unwrap().contains("no_cover_popup"));
}
