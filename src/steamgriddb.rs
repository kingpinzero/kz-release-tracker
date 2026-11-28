//! Covers from SteamGridDB, for the games the Libretro archive does not have (modern ones above all).
//!
//! It needs the user's own free API key (steamgriddb.com > Preferences > API), typed in Settings. The key
//! is only ever sent to steamgriddb.com. Nothing is bundled: the lists and the pictures are fetched by the
//! user's own copy of the app, when the user asks for covers. No Windows code: it is all unit-tested.

use super::*;

pub const API: &str = "https://www.steamgriddb.com/api/v2";
const MAX_GRID_BYTES: usize = 6_000_000;

fn enc(s: &str) -> String {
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

#[derive(Debug, Clone, PartialEq)]
pub struct Game {
    pub id: u64,
    pub name: String,
    pub verified: bool,
}

/// The games SteamGridDB knows under a name (best first, as it ranks them).
pub fn search_games(net: &dyn Net, key: &str, title: &str) -> Result<Vec<Game>, GitHubError> {
    if key.trim().is_empty() || title.trim().is_empty() {
        return Ok(Vec::new());
    }
    let v = net.http_json_auth(&format!("{}/search/autocomplete/{}", API, enc(title.trim())), key.trim())?;
    Ok(games_from(&v))
}

pub fn games_from(v: &Value) -> Vec<Game> {
    v.get("data")
        .and_then(|d| d.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|g| {
                    Some(Game { id: g.get("id")?.as_u64()?, name: g.get("name")?.as_str()?.to_string(), verified: g.get("verified").and_then(|x| x.as_bool()).unwrap_or(false) })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The game whose name is the title (verified ones first); `None` when no name is the same.
pub fn exact_game<'a>(title: &str, games: &'a [Game]) -> Option<&'a Game> {
    let nt = normalise(title);
    if nt.is_empty() {
        return None;
    }
    let mut same: Vec<&Game> = games.iter().filter(|g| normalise(&g.name) == nt).collect();
    same.sort_by_key(|g| !g.verified);
    same.first().copied()
}

/// Whether a picture address may be fetched: https, on SteamGridDB's own sites.
pub fn grid_url_ok(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let host = rest.split('/').next().unwrap_or("");
    !host.contains('@') && !host.contains(':') && (host == "steamgriddb.com" || host.ends_with(".steamgriddb.com"))
}

/// The best box-art picture among the grids of a game: tall ones first (a box), then the best score.
pub fn best_grid(v: &Value) -> Option<String> {
    let mut best: Option<(bool, i64, String)> = None;
    for g in v.get("data")?.as_array()? {
        let Some(url) = g.get("url").and_then(|u| u.as_str()).filter(|u| grid_url_ok(u)) else { continue };
        let (w, h) = (g.get("width").and_then(|x| x.as_i64()).unwrap_or(0), g.get("height").and_then(|x| x.as_i64()).unwrap_or(0));
        let score = g.get("score").and_then(|x| x.as_i64()).unwrap_or(0);
        let cand = (h >= w, score, url.to_string());
        if best.as_ref().is_none_or(|b| (cand.0, cand.1) > (b.0, b.1)) {
            best = Some(cand);
        }
    }
    best.map(|b| b.2)
}

/// Fetch the best grid of a game and make it ready to keep (a small JPEG).
pub fn download_grid(net: &dyn Net, key: &str, game: u64) -> Result<Vec<u8>, GitHubError> {
    let url = format!(
        "{}/grids/game/{}?dimensions=600x900,342x482,660x930,512x512,1024x1024&types=static&nsfw=false&humor=false&mimes={}",
        API,
        game,
        enc("image/png,image/jpeg")
    );
    let v = net.http_json_auth(&url, key.trim())?;
    let pic = best_grid(&v).ok_or_else(|| GitHubError::NotFound(t("No picture found for this project.").into()))?;
    let bytes = net.http_bytes(&pic, MAX_GRID_BYTES)?;
    prepare_cover(&bytes).map_err(|_| GitHubError::Other(t("The picture could not be read.").into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::MockNet;

    fn games() -> Vec<Game> {
        games_from(&serde_json::json!({"success":true,"data":[
            {"id":1,"name":"Forza Horizon 2 Presents Fast & Furious","verified":false,"types":["steam"]},
            {"id":2,"name":"Forza Horizon 2","verified":true,"types":["steam"]},
            {"id":3,"name":"forza horizon 2","verified":false},
            {"name":"no id"}]}))
    }

    #[test]
    fn games_are_read_and_matched_by_name() {
        let g = games();
        assert_eq!(g.len(), 3);
        assert_eq!(exact_game("Forza Horizon 2", &g).map(|x| x.id), Some(2)); // the verified one
        assert_eq!(exact_game("Forza Horizon", &g), None);
        assert_eq!(exact_game("", &g), None);
    }

    #[test]
    fn only_steamgriddb_pictures_are_taken() {
        assert!(grid_url_ok("https://cdn2.steamgriddb.com/grid/abc.png"));
        assert!(grid_url_ok("https://steamgriddb.com/x.png"));
        assert!(!grid_url_ok("http://cdn2.steamgriddb.com/x.png"));
        assert!(!grid_url_ok("https://steamgriddb.com.evil.com/x.png"));
        assert!(!grid_url_ok("https://evil.com/steamgriddb.com/x.png"));
        assert!(!grid_url_ok("https://cdn2.steamgriddb.com@evil.com/x.png"));
    }

    #[test]
    fn the_best_grid_is_a_tall_one_with_the_best_score() {
        let v = serde_json::json!({"data":[
            {"url":"https://cdn2.steamgriddb.com/a.png","width":920,"height":430,"score":50},
            {"url":"https://cdn2.steamgriddb.com/b.png","width":600,"height":900,"score":3},
            {"url":"https://cdn2.steamgriddb.com/c.png","width":600,"height":900,"score":9},
            {"url":"https://evil.com/d.png","width":600,"height":900,"score":99}]});
        assert_eq!(best_grid(&v), Some("https://cdn2.steamgriddb.com/c.png".to_string()));
        assert_eq!(best_grid(&serde_json::json!({"data":[]})), None);
        assert_eq!(best_grid(&serde_json::json!({})), None);
    }

    #[test]
    fn a_game_is_searched_and_its_grid_downloaded() {
        let mut png = Vec::new();
        {
            let mut e = png::Encoder::new(&mut png, 600, 900);
            e.set_color(png::ColorType::Rgb);
            e.set_depth(png::BitDepth::Eight);
            e.write_header().unwrap().write_image_data(&vec![90u8; 600 * 900 * 3]).unwrap();
        }
        let net = MockNet::new(Ok(String::new()))
            .url(&format!("{}/search/autocomplete/Forza%20Horizon%202", API), Ok(serde_json::json!({"data":[{"id":2,"name":"Forza Horizon 2","verified":true}]})))
            .url(&format!("{}/grids/game/2?", API), Ok(serde_json::json!({"data":[{"url":"https://cdn2.steamgriddb.com/c.png","width":600,"height":900,"score":9}]})))
            .bytes("https://cdn2.steamgriddb.com/c.png", Ok(png));
        let found = search_games(&net, "KEY", "Forza Horizon 2").unwrap();
        assert_eq!(found[0].id, 2);
        let jpg = download_grid(&net, "KEY", 2).unwrap();
        let pm = read_cover(&jpg).unwrap();
        assert_eq!((pm.w, pm.h), (171, 256)); // tall box: longest side 256
        // no key: no request at all
        assert!(search_games(&MockNet::new(Ok(String::new())), "  ", "x").unwrap().is_empty());
    }
}
