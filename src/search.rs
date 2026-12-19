//! Ranking for launcher and clipboard results.

use crate::apps::App;
use crate::history::{Clip, Kind};
use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};
use std::collections::HashMap;

pub struct Fuzzy {
    matcher: Matcher,
    buf: Vec<char>,
}

impl Fuzzy {
    pub fn new() -> Self {
        Self { matcher: Matcher::new(Config::DEFAULT), buf: Vec::new() }
    }

    pub fn score(&mut self, pattern: &Pattern, haystack: &str) -> Option<u32> {
        pattern.score(Utf32Str::new(haystack, &mut self.buf), &mut self.matcher)
    }
}

pub fn pattern(query: &str) -> Pattern {
    Pattern::parse(query, CaseMatching::Ignore, Normalization::Smart)
}

/// Apps by fuzzy score, with a boost for prefix matches and frequent use.
pub fn apps(fuzzy: &mut Fuzzy, apps: &[App], usage: &HashMap<String, u32>, query: &str, limit: usize) -> Vec<usize> {
    let pat = pattern(query);
    let q = query.to_lowercase();
    let mut scored: Vec<(u32, usize)> = apps
        .iter()
        .enumerate()
        .filter_map(|(i, app)| {
            let score = fuzzy.score(&pat, &app.name)?;
            let name = app.name.to_lowercase();
            let prefix = if name.starts_with(&q) {
                300
            } else if name.split_whitespace().any(|w| w.starts_with(&q)) {
                150
            } else {
                0
            };
            let used = usage.get(&*app.path.to_string_lossy()).copied().unwrap_or(0).min(30) * 10;
            Some((score + prefix + used, i))
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(apps[a.1].name.len().cmp(&apps[b.1].name.len())));
    scored.into_iter().take(limit).map(|(_, i)| i).collect()
}

/// Every word of the query must appear in the clip (or its source app), case-insensitive.
/// Keeps recency order, which is what people expect from a clipboard.
pub fn clip_matches(clip: &Clip, words: &[String]) -> bool {
    if words.is_empty() {
        return true;
    }
    let text = if clip.kind == Kind::Image { clip.text.clone() } else { clip.text.chars().take(20_000).collect() };
    let hay = format!("{} {}", text, clip.app.as_deref().unwrap_or("")).to_lowercase();
    words.iter().all(|w| hay.contains(w.as_str()))
}

pub fn words(query: &str) -> Vec<String> {
    query.split_whitespace().map(str::to_lowercase).collect()
}

/// File paths ranked: name starts with the query first, then shorter paths.
pub fn rank_files(mut paths: Vec<String>, query: &str, limit: usize) -> Vec<String> {
    let q = query.to_lowercase();
    let key = |p: &String| {
        let name = p.rsplit('/').next().unwrap_or(p).to_lowercase();
        (!name.starts_with(&q), !name.contains(&q), p.matches('/').count(), p.len())
    };
    paths.sort_by_key(key);
    paths.truncate(limit);
    paths
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn app(name: &str) -> App {
        App { name: name.into(), path: PathBuf::from(format!("/Applications/{name}.app")), icon: None, exec: None }
    }

    #[test]
    fn app_ranking() {
        let list = vec![app("Safari"), app("System Settings"), app("Slack"), app("Font Book")];
        let mut f = Fuzzy::new();
        let usage = HashMap::new();
        assert_eq!(list[apps(&mut f, &list, &usage, "saf", 5)[0]].name, "Safari");
        assert_eq!(list[apps(&mut f, &list, &usage, "set", 5)[0]].name, "System Settings");
        assert_eq!(list[apps(&mut f, &list, &usage, "ss", 5)[0]].name, "System Settings");
        // Usage lifts Slack over Safari for "s".
        let usage: HashMap<String, u32> = [("/Applications/Slack.app".to_string(), 10)].into();
        assert_eq!(list[apps(&mut f, &list, &usage, "s", 5)[0]].name, "Slack");
        assert!(apps(&mut f, &list, &usage, "zzz", 5).is_empty());
    }

    #[test]
    fn files() {
        let ranked = rank_files(
            vec!["/Users/a/deep/x/notes-old.md".into(), "/Users/a/Notes.md".into(), "/Users/a/my-notes.txt".into()],
            "notes",
            2,
        );
        assert_eq!(ranked, vec!["/Users/a/Notes.md".to_string(), "/Users/a/deep/x/notes-old.md".to_string()]);
    }
}
