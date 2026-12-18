//! Live wallpapers from motionbgs.com, one at a time and only when the user picks one: the site's own « HD Wallpaper »
//! button, saved in the user's wallpaper folder. Nothing of the site ships with Nyxbar.

use std::path::Path;
use std::time::Duration;

pub const SITE: &str = "https://motionbgs.com/";
/// Far above any wallpaper of the site; stops a wrong answer from filling the disk.
const MAX: usize = 400 << 20;

/// The page name in a link to the site (« https://motionbgs.com/koi-pond-afternoon »). None for its lists, its other
/// pages and other sites.
pub fn slug(link: &str) -> Option<String> {
    let rest = link.trim().strip_prefix("https://").or_else(|| link.trim().strip_prefix("http://")).unwrap_or(link.trim());
    let rest = rest.strip_prefix("www.").unwrap_or(rest).strip_prefix("motionbgs.com/")?;
    let name = rest.split(['?', '#']).next()?.trim_end_matches('/');
    let ok = name.len() > 2 && name.len() < 120 && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') && !name.bytes().all(|b| b.is_ascii_digit());
    (ok && !["4k", "mobile", "gifs", "page", "dl"].contains(&name)).then(|| name.to_string())
}

/// The number of the wallpaper in its page's download button.
fn number(page: &str) -> Option<u32> {
    let i = page.find("/dl/hd/").or_else(|| page.find("/dl/4k/"))? + "/dl/hd/".len();
    page[i..].chars().take_while(char::is_ascii_digit).collect::<String>().parse().ok()
}

/// Saves the wallpaper `name` as `to`. `id`: its number when known (else read from its page). `progress`: percent.
pub async fn download(name: &str, id: Option<u32>, to: &Path, progress: impl Fn(u8)) -> Result<(), String> {
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(12))
        .read_timeout(Duration::from_secs(30))
        .user_agent(concat!("Nyxbar/", env!("CARGO_PKG_VERSION"), " (Windows)"))
        .build()
        .map_err(|e| e.to_string())?;
    let page = format!("{SITE}{name}");
    let id = match id {
        Some(id) => id,
        None => {
            let html = client.get(&page).send().await.and_then(|r| r.error_for_status()).map_err(|e| e.to_string())?.text().await.map_err(|e| e.to_string())?;
            number(&html).ok_or("no download on that page")?
        }
    };
    let mut res = client.get(format!("{SITE}dl/hd/{id}")).header("Referer", &page).send().await.and_then(|r| r.error_for_status()).map_err(|e| e.to_string())?;
    let total = res.content_length().unwrap_or(0) as usize;
    let mut bytes = Vec::with_capacity(total.min(MAX));
    let mut told = 0;
    while let Some(chunk) = res.chunk().await.map_err(|e| e.to_string())? {
        bytes.extend_from_slice(&chunk);
        if bytes.len() > MAX {
            return Err("the file is too large".into());
        }
        let pct = if total > 0 { (bytes.len() * 100 / total).min(99) as u8 } else { 0 };
        if pct > told {
            told = pct;
            progress(pct);
        }
    }
    // An MP4 starts with its `ftyp` box; a web page (an error, a check) does not.
    if bytes.get(4..8) != Some(b"ftyp".as_slice()) {
        return Err("the site did not send a video".into());
    }
    if let Some(dir) = to.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let part = to.with_extension("part");
    std::fs::write(&part, &bytes).and_then(|()| std::fs::rename(&part, to)).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_name_a_wallpaper_or_nothing() {
        assert_eq!(slug(" https://motionbgs.com/koi-pond-afternoon ").as_deref(), Some("koi-pond-afternoon"));
        assert_eq!(slug("https://www.motionbgs.com/night-sky/?x=1").as_deref(), Some("night-sky"));
        for no in ["https://motionbgs.com/", "https://motionbgs.com/tag:japan/", "https://motionbgs.com/2/", "https://motionbgs.com/4k/", "https://example.com/koi", "motionbgs.com/../x", ""] {
            assert_eq!(slug(no), None, "{no}");
        }
    }

    #[test]
    fn the_number_comes_from_the_download_button() {
        assert_eq!(number(r#"<a href="/dl/4k/10355"></a><a href="/dl/hd/10355">HD</a>"#), Some(10355));
        assert_eq!(number(r#"<a href="/dl/4k/77">4K</a>"#), Some(77));
        assert_eq!(number("<html>"), None);
    }
}
