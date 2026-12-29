//! The dedicated server's word list (docs/mutes.md), without the game: `server.toml`'s `[chat_filter]` and the
//! matcher for the slur list (`data/slurs.txt`, or the owner's `words_file`). The server's hub
//! (`horizon_client::lan`) asks it, through the engine's `horizon_server_files::chat_guard` hook, when a mod
//! calls `text_allowed`.

use serde::{Deserialize, Serialize};
use std::path::Path;

mod normalise;

use horizon_server_files::chat_guard::{self, ChatGuard, Loaded};
pub use normalise::{Run, Text};

/// The list built into the game, used when `words_file` is empty.
pub const DEFAULT_WORDS: &str = include_str!("../data/slurs.txt");

/// Settings of the mutes, bans and log the filter had: still accepted, whatever they hold, so that an old
/// `server.toml` loads.
const RETIRED_KEYS: [&str; 6] = [
    "mute_after",
    "tempban_after",
    "window_minutes",
    "mute_minutes",
    "tempban_hours",
    "log",
];

/// `server.toml`'s `[chat_filter]`: on by default.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub enabled: bool,
    /// The slur list, relative to the server's folder; empty: the list built into the game.
    pub words_file: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            enabled: true,
            words_file: String::new(),
        }
    }
}

impl Config {
    /// The `[chat_filter]` section of a whole `server.toml`; the default without it.
    pub fn from_server_toml(text: &str) -> Result<Self, String> {
        #[derive(Deserialize)]
        struct File {
            #[serde(default)]
            chat_filter: Config,
        }
        // Other sections are the supervisor's to check: only this one is read here.
        let mut table: toml::Table = toml::from_str(text).map_err(|e| e.to_string())?;
        let mut only = toml::Table::new();
        if let Some(mut section) = table.remove("chat_filter") {
            if let Some(settings) = section.as_table_mut() {
                for key in RETIRED_KEYS {
                    settings.remove(key);
                }
            }
            only.insert("chat_filter".into(), section);
        }
        let file: File = only
            .try_into()
            .map_err(|e: toml::de::Error| format!("[chat_filter]: {e}"))?;
        Ok(file.chat_filter)
    }
}

/// How an entry of the list matches.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    /// Inside a longer word too.
    Embedded,
    /// Only as a whole word.
    Whole,
    /// Inside a word, or spread over several words from the start of one.
    Spread,
}

#[derive(Debug)]
struct Entry {
    runs: Vec<Run>,
    kind: Kind,
}

/// The slur list, compiled: each entry's letters as runs, indexed by first letter.
#[derive(Debug)]
pub struct Filter {
    entries: Vec<Entry>,
    by_first: [Vec<usize>; 27],
    /// Words never matched: exact (`false`) or as a prefix (`true`).
    allowed: Vec<(Vec<Run>, bool)>,
}

impl Filter {
    /// Compiles a list in `data/slurs.txt`'s format.
    pub fn new(list: &str) -> Self {
        let mut f = Filter {
            entries: Vec::new(),
            by_first: Default::default(),
            allowed: Vec::new(),
        };
        for line in list.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(word) = line.strip_prefix('!') {
                let (word, prefix) = match word.strip_suffix('*') {
                    Some(w) => (w, true),
                    None => (word, false),
                };
                // An allow entry with no letters would allow every word (an empty prefix).
                let runs = normalise::word(word);
                if !runs.is_empty() {
                    f.allowed.push((runs, prefix));
                }
                continue;
            }
            let (kind, word) = match line.as_bytes()[0] {
                b'=' => (Kind::Whole, &line[1..]),
                b'~' => (Kind::Spread, &line[1..]),
                _ => (Kind::Embedded, line),
            };
            let runs = normalise::word(word);
            let Some(first) = runs.first() else {
                continue;
            };
            f.by_first[usize::from(first.letter)].push(f.entries.len());
            f.entries.push(Entry { runs, kind });
        }
        f
    }

    /// The built-in list.
    pub fn default_list() -> Self {
        Self::new(DEFAULT_WORDS)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Whether `text` holds a slur of the list.
    pub fn matches(&self, text: &str) -> bool {
        let t = Text::new(text);
        let runs = &t.runs;
        for &(start, end) in t.words.iter().chain(&t.spaced) {
            if self.word_hits(&runs[start..end]) {
                return true;
            }
        }
        // Spread entries over the whole text, from the start of a word, across at least two.
        for (w, &at) in t.joined_at.iter().enumerate() {
            for &e in &self.by_first[usize::from(t.joined[at].letter)] {
                let e = &self.entries[e];
                if e.kind == Kind::Spread
                    && fits(&e.runs, &t.joined[at..], false)
                    && t.spans_words(w, e.runs.len())
                {
                    return true;
                }
            }
        }
        false
    }

    /// Whether one word holds a slur, after what the allow entries excuse. Allow entries and
    /// whole-word blocks are tied to the word as it was written, from its first run to its last.
    fn word_hits(&self, word: &[Run]) -> bool {
        // A whole word that is allowed is excused, whatever a prefix would leave of it.
        if self
            .allowed
            .iter()
            .any(|(a, prefix)| !*prefix && fits(a, word, true))
        {
            return false;
        }
        // The longest allowed prefix that starts the word covers the most: what it leaves is
        // scanned once, and text a shorter prefix would leave but this one covers is not flagged.
        let longest = self
            .allowed
            .iter()
            .filter(|(a, prefix)| *prefix && fits(a, word, false))
            .map(|(a, _)| a.len())
            .max();
        if let Some(covered) = longest {
            // It excuses what it matches, with every repeat of its last letter. What is left is
            // scanned for blocked words inside it: a whole-word block never matches it (it is
            // part of a longer word), and no allow entry applies to it (it is no word of its own).
            return self.embedded_hit(&word[covered..]);
        }
        for at in 0..word.len() {
            for &e in &self.by_first[usize::from(word[at].letter)] {
                let e = &self.entries[e];
                let whole = e.kind == Kind::Whole;
                if (!whole || at == 0) && fits(&e.runs, &word[at..], whole) {
                    return true;
                }
            }
        }
        false
    }

    /// Whether `runs`, the end of a longer word, hold a blocked word inside them.
    fn embedded_hit(&self, runs: &[Run]) -> bool {
        (0..runs.len()).any(|at| {
            self.by_first[usize::from(runs[at].letter)]
                .iter()
                .map(|&e| &self.entries[e])
                .any(|e| e.kind != Kind::Whole && fits(&e.runs, &runs[at..], false))
        })
    }
}

/// Whether `entry`'s runs start `runs` (are all of it with `whole`): the same letters, each at least
/// as many times as the entry has it.
fn fits(entry: &[Run], runs: &[Run], whole: bool) -> bool {
    if runs.len() < entry.len() || (whole && runs.len() != entry.len()) {
        return false;
    }
    entry
        .iter()
        .zip(runs)
        .all(|(e, r)| e.letter == r.letter && r.count >= e.count)
}

impl ChatGuard for Filter {
    fn matches(&self, text: &str) -> bool {
        Filter::matches(self, text)
    }
}

/// `server.toml`'s `[chat_filter]` for the dedicated server ([`chat_guard::install`] it at startup): on
/// by default, off (with an error logged) when the section is wrong. `words_file` is read from `dir`; an
/// unreadable one falls back to the built-in list, with a warning.
pub fn load(server_toml: &str, dir: &Path) -> Loaded {
    let mut loaded = Loaded::default();
    let config = match Config::from_server_toml(server_toml) {
        Ok(config) => config,
        Err(e) => {
            loaded.log.push((
                "ERROR",
                format!("server.toml: {e}; text_allowed refuses nothing extra"),
            ));
            return loaded;
        }
    };
    if !config.enabled {
        return loaded;
    }
    let filter = if config.words_file.is_empty() {
        Filter::default_list()
    } else {
        match std::fs::read_to_string(dir.join(&config.words_file)) {
            Ok(text) => Filter::new(&text),
            Err(e) => {
                loaded.log.push((
                    "WARN",
                    format!(
                        "chat_filter.words_file {}: {e}; using the built-in list",
                        config.words_file
                    ),
                ));
                Filter::default_list()
            }
        }
    };
    loaded.log.push((
        "INFO",
        format!(
            "Chat filter on: {} words (server.toml [chat_filter]; enabled = false turns it off)",
            filter.len()
        ),
    ));
    loaded.guard = Some(Box::new(filter));
    loaded
}

/// Gives the dedicated server this word list.
pub fn install() {
    chat_guard::install(load);
}

#[cfg(test)]
mod tests;
