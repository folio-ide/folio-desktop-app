//! Two-level (disk TTL + caller memory) fetcher for GitHub user profiles and READMEs.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde::Deserialize;

use super::GithubProfile;

/// Disk cache freshness TTL for GitHub profile metadata and READMEs (7 days).
const PROFILE_CACHE_TTL: Duration = Duration::from_secs(7 * 24 * 3600);
/// Maximum accepted README payload (1 MB).
const MAX_README_BYTES: usize = 1024 * 1024;
/// User-Agent header required by the GitHub REST API.
const USER_AGENT: &str = "Folio-Desktop/0.2";

#[derive(Deserialize)]
struct GithubUserResponse {
    login: String,
    name: Option<String>,
    bio: Option<String>,
    company: Option<String>,
    location: Option<String>,
    blog: Option<String>,
    html_url: String,
    followers: u64,
    public_repos: u64,
}

fn cache_dir() -> Option<PathBuf> {
    dirs::cache_dir().map(|base| base.join("folio").join("github-profiles"))
}

fn sanitize_cache_key(username: &str) -> String {
    username
        .trim()
        .to_ascii_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect()
}

fn read_cached_profile(path: &Path) -> (Option<GithubProfile>, bool) {
    let is_fresh = fs::metadata(path)
        .and_then(|m| m.modified())
        .and_then(|mtime| SystemTime::now().duration_since(mtime).map_err(std::io::Error::other))
        .is_ok_and(|age| age < PROFILE_CACHE_TTL);

    let profile = fs::read_to_string(path)
        .ok()
        .and_then(|json| serde_json::from_str::<GithubProfile>(&json).ok());

    (profile, is_fresh)
}

fn write_cached_profile(path: &Path, profile: &GithubProfile) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
        if let Ok(json) = serde_json::to_string(profile) {
            let _ = fs::write(path, json);
        }
    }
}

fn fetch_profile_readme(client: &reqwest::blocking::Client, login: &str) -> Option<String> {
    let api_url = format!("https://api.github.com/repos/{login}/{login}/readme");
    if let Ok(resp) = client
        .get(&api_url)
        .header("User-Agent", USER_AGENT)
        .header("Accept", "application/vnd.github.raw+json")
        .send()
        && resp.status().is_success()
        && let Ok(text) = resp.text()
        && text.len() <= MAX_README_BYTES
        && !text.trim().is_empty()
    {
        return Some(text);
    }

    // Fallback to raw.githubusercontent.com without API rate limit consumption.
    for branch in ["main", "master"] {
        let raw_url =
            format!("https://raw.githubusercontent.com/{login}/{login}/{branch}/README.md");
        if let Ok(resp) = client
            .get(&raw_url)
            .header("User-Agent", USER_AGENT)
            .send()
            && resp.status().is_success()
            && let Ok(text) = resp.text()
            && text.len() <= MAX_README_BYTES
            && !text.trim().is_empty()
        {
            return Some(text);
        }
    }
    None
}

/// Fetches a GitHub profile and its `<username>/<username>/README.md`, honoring disk cache.
///
/// When `force_refresh` is `false` and a fresh cache entry exists (< 7 days old), returns it
/// immediately without network calls. If offline or rate-limited, returns any stale cached entry.
#[must_use]
pub(crate) fn fetch_github_profile_cached(
    username: &str,
    force_refresh: bool,
) -> Option<GithubProfile> {
    let key = sanitize_cache_key(username);
    if key.is_empty() {
        return None;
    }

    let cache_path = cache_dir().map(|dir| dir.join(format!("{key}.json")));
    let cached = cache_path.as_deref().map(read_cached_profile);

    if !force_refresh
        && let Some((Some(profile), true)) = &cached
    {
        return Some(profile.clone());
    }

    let stale_fallback = cached.and_then(|(profile, _)| profile);
    let Ok(client) = folio_extensions::infrastructure::shared_http_client() else {
        return stale_fallback;
    };

    let user_url = format!("https://api.github.com/users/{username}");
    let user_resp = client
        .get(&user_url)
        .header("User-Agent", USER_AGENT)
        .header("Accept", "application/vnd.github+json")
        .send();

    let profile = match user_resp {
        Ok(resp) if resp.status().is_success() => {
            let Ok(user) = resp.json::<GithubUserResponse>() else {
                return stale_fallback;
            };
            let readme_markdown = fetch_profile_readme(client, &user.login);
            GithubProfile {
                login: user.login,
                name: user.name,
                bio: user.bio,
                company: user.company,
                location: user.location,
                blog: user.blog.filter(|b| !b.trim().is_empty()),
                html_url: user.html_url,
                followers: user.followers,
                public_repos: user.public_repos,
                readme_markdown,
            }
        }
        Ok(_) => {
            // If user API is rate-limited, still try raw README directly.
            let readme_markdown = fetch_profile_readme(client, username);
            if readme_markdown.is_none() {
                return stale_fallback;
            }
            GithubProfile {
                login: username.to_owned(),
                name: None,
                bio: None,
                company: None,
                location: None,
                blog: None,
                html_url: format!("https://github.com/{username}"),
                followers: 0,
                public_repos: 0,
                readme_markdown,
            }
        }
        Err(_) => return stale_fallback,
    };

    if let Some(path) = cache_path.as_deref() {
        write_cached_profile(path, &profile);
    }

    Some(profile)
}
