//! Collaborator aggregation and GitHub profile caching for the Team view.

mod fetch;
mod html;
mod native_parser;
mod viewer;

use std::collections::HashMap;

use folio_vcs::GraphRow;
use serde::{Deserialize, Serialize};

use crate::avatars::{looks_like_github_username, normalize_email};

pub(crate) use fetch::fetch_github_profile_cached;
pub(crate) use html::{ReadmeTheme, render_profile_readme_html};
pub(crate) use native_parser::{ProfileBlock, ProfileImage, parse_profile_readme_blocks};
pub(crate) use viewer::{launch_animated_profile_viewer, maybe_run_profile_viewer_from_args};

/// Aggregated statistics for a single repository contributor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CollaboratorSummary {
    /// Display name from the most recent commit by this author.
    pub(crate) name: String,
    /// Normalized author email (also used as cache key for avatars).
    pub(crate) email: String,
    /// Best-effort GitHub username resolved from `noreply` email or handle-shaped name.
    pub(crate) github_username: Option<String>,
    /// Total number of commits present in the loaded commit graph.
    pub(crate) commit_count: usize,
    /// Human-readable relative date of the most recent commit.
    pub(crate) last_commit_date: String,
    /// Subject line of the most recent commit.
    pub(crate) last_commit_subject: String,
}

/// Cached GitHub user metadata and optional profile `README.md`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct GithubProfile {
    /// GitHub handle (`login`).
    pub(crate) login: String,
    /// Full display name if public.
    pub(crate) name: Option<String>,
    /// Short biography line if set.
    pub(crate) bio: Option<String>,
    /// Company / organization field if set.
    pub(crate) company: Option<String>,
    /// Location field if set.
    pub(crate) location: Option<String>,
    /// Public website / blog URL if set.
    pub(crate) blog: Option<String>,
    /// Direct URL to the GitHub profile page.
    pub(crate) html_url: String,
    /// Number of followers.
    pub(crate) followers: u64,
    /// Number of public repositories.
    pub(crate) public_repos: u64,
    /// Raw Markdown/HTML contents of `<login>/<login>/README.md`, if present.
    pub(crate) readme_markdown: Option<String>,
}

/// In-memory load state for a contributor's GitHub profile.
#[derive(Debug, Clone)]
pub(crate) enum ProfileEntry {
    /// Network / disk load is currently running.
    Loading,
    /// Successfully loaded profile data (may or may not contain a README).
    Loaded(GithubProfile),
    /// Could not resolve or fetch a public GitHub profile.
    Missing,
}

/// Extracts a GitHub username from a `users.noreply.github.com` email or valid handle name.
#[must_use]
pub(crate) fn resolve_github_username(author_name: &str, email: &str) -> Option<String> {
    let normalized = normalize_email(email);
    if let Some(local) = normalized.strip_suffix("@users.noreply.github.com") {
        let username = local.split_once('+').map_or(local, |(_, name)| name);
        if looks_like_github_username(username) {
            return Some(username.to_owned());
        }
    }
    let trimmed = author_name.trim();
    if looks_like_github_username(trimmed) {
        return Some(trimmed.to_owned());
    }
    None
}

/// Aggregates unique contributors from the loaded commit graph, sorted by commit count.
#[must_use]
pub(crate) fn build_collaborators(graph: &[GraphRow]) -> Vec<CollaboratorSummary> {
    let mut by_email: HashMap<String, CollaboratorSummary> = HashMap::new();

    for row in graph {
        let email = normalize_email(&row.commit.author_email);
        if let Some(existing) = by_email.get_mut(&email) {
            existing.commit_count += 1;
            if existing.github_username.is_none() {
                existing.github_username =
                    resolve_github_username(&row.commit.author_name, &row.commit.author_email);
            }
        } else {
            by_email.insert(
                email.clone(),
                CollaboratorSummary {
                    name: row.commit.author_name.clone(),
                    email,
                    github_username: resolve_github_username(
                        &row.commit.author_name,
                        &row.commit.author_email,
                    ),
                    commit_count: 1,
                    last_commit_date: row.commit.relative_date.clone(),
                    last_commit_subject: row.commit.subject.clone(),
                },
            );
        }
    }

    let mut collaborators: Vec<CollaboratorSummary> = by_email.into_values().collect();
    collaborators.sort_by(|a, b| {
        b.commit_count
            .cmp(&a.commit_count)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    collaborators
}
