// The test texts spell the slurs the filter must refuse: that is what they test.
use super::*;

fn filter() -> Filter {
    Filter::default_list()
}

#[test]
fn normalising_catches_the_usual_disguises() {
    let f = filter();
    for text in [
        "nigger",
        "NIGGER",
        "shut up nigga",
        "Niggers",
        "n1gg3r",
        "ni99a",
        "N!GGA",
        "nigg@",
        "n.i.g.g.e.r",
        "n_i_g_g_a",
        "n i g g e r",
        "n i gg a",
        "nig ger",
        "nig  gaaa",
        "niiiiggggggerrrrr",
        "ñíggér",
        "ｎｉｇｇｅｒ",
        "Niggeг",         // Cyrillic ghe for r
        "nіgger",         // Cyrillic i
        "nigg\u{0435}r",  // Cyrillic e
        "n\u{200B}igger", // a zero-width space
        "n\u{0301}igger", // a combining accent
        "𝐧𝐢𝐠𝐠𝐞𝐫",
        "ⓝⓘⓖⓖⓐ",
        "ɴɪɢɢᴀ",
        "hi nig",
        "f a g",
        "fag!",
        "you $pic",
        "FAGGOTINO-CHAN",
        "sandnigger",
        "lol kike",
    ] {
        assert!(f.matches(text), "{text:?} should be refused");
    }
}

#[test]
fn ordinary_words_pass() {
    let f = filter();
    for text in [
        "hello",
        "Niger",
        "I live in Niger",
        "Nigeria and the Niger river",
        "nigerian food",
        "proud2benigerian",
        "don't snigger",
        "sniggering at that",
        "a niggardly offer",
        "knight",
        "qKnights",
        "its still night",
        "anyone able to boot the latest nightly version?",
        "i hate nighbours",
        "can someune give mi night vision",
        "suspicious stew",
        "spicy food",
        "a raccoon in a cocoon",
        "Scunthorpe",
        "bigger trigger digger",
        "gg",
        "gg ez",
        "mini gg all",
        "kniga",
        "shenanigans",
        "dignity and signing",
        "Pakistan",
        "chinking glasses",
        "the trannys? no: transmission",
        "1nicerOli",
        "ask me evernig",
        "冰淇淋",
        "привет",
        "",
        "!!!",
    ] {
        assert!(!f.matches(text), "{text:?} should pass");
    }
}

#[test]
fn a_custom_list_has_the_same_syntax() {
    let f = Filter::new("# comment\n=bad\n~worse\nmeh\n!mehish*\n");
    assert!(f.matches("so bad"));
    assert!(!f.matches("badly"));
    assert!(f.matches("wor se"));
    assert!(f.matches("xxmehxx"));
    assert!(!f.matches("mehishness"));
    assert!(!f.matches("me h"));
}

#[test]
fn a_large_custom_list_keeps_rules_past_the_u16_boundary() {
    let list = "alpha\n".repeat(65_536) + "~omega\n";
    let filter = Filter::new(&list);
    assert_eq!(filter.len(), 65_537);
    assert!(filter.matches("alpha"));
    assert!(filter.matches("omega"));
    assert!(filter.matches("o me ga"));
    assert!(!filter.matches("hello"));
}

#[test]
fn a_missing_words_file_falls_back_to_the_built_in_list() {
    let loaded = load(
        "[chat_filter]\nwords_file = \"nope.txt\"\n",
        Path::new("/nonexistent-horizon"),
    );
    let (level, line) = &loaded.log[0];
    assert_eq!(*level, "WARN");
    assert!(line.contains("nope.txt"), "{line}");
    assert!(loaded.guard.unwrap().matches("nigger"));
}

#[test]
fn the_section_reads_from_server_toml() {
    let c = Config::from_server_toml("[server]\nport = 25565\n").unwrap();
    assert_eq!(c, Config::default());
    assert!(c.enabled);
    let c = Config::from_server_toml("[chat_filter]\nenabled = true\nwords_file = \"slurs.txt\"\n")
        .unwrap();
    assert_eq!(c.words_file, "slurs.txt");
    assert!(
        !Config::from_server_toml("[chat_filter]\nenabled = false\n")
            .unwrap()
            .enabled
    );
    assert!(Config::from_server_toml("[chat_filter]\nmute = 2\n").is_err());
}

/// The settings of the mutes, bans and log that are gone: no value of theirs turns the word list off.
#[test]
fn the_retired_settings_of_an_old_server_toml_are_ignored() {
    for retired in [
        "mute_after = 3\nmute_minutes = 0\n",
        "tempban_after = 5\ntempban_hours = 0\n",
        "window_minutes = 0\nlog = \"\"\n",
        "mute_after = -1\nmute_minutes = \"ten\"\nlog = false\n",
    ] {
        let toml = format!("[chat_filter]\n{retired}");
        let loaded = load(&toml, Path::new("/nonexistent-horizon"));
        let guard = loaded.guard.unwrap_or_else(|| panic!("{:?}", loaded.log));
        assert!(guard.matches("nigger"), "{retired}");
    }
}

#[test]
fn a_message_costs_little() {
    // A long message through the whole list stays far below a tick (debug builds included).
    let f = filter();
    let text = "the quick brown fox jumps over the lazy dog ".repeat(6);
    let start = std::time::Instant::now();
    for _ in 0..1000 {
        assert!(!f.matches(&text));
    }
    assert!(start.elapsed().as_millis() < 2000, "{:?}", start.elapsed());
}

#[test]
fn an_allow_line_without_letters_allows_nothing() {
    for line in ["!*", "!-*", "!", "!-"] {
        let f = Filter::new(&format!("nigger\n{line}\n"));
        assert!(f.matches("nigger"), "{line}");
    }
}

#[test]
fn invisible_letters_dont_split_a_word() {
    // The Hangul fillers are letters that render as nothing; the others are no letters at all.
    let plain = Text::new("nigger");
    for c in [
        '\u{115F}',
        '\u{1160}',
        '\u{3164}',
        '\u{FFA0}',
        '\u{2800}',
        '\u{180E}',
        '\u{34F}',
        '\u{61C}',
        '\u{17B4}',
        '\u{17B5}',
        '\u{FE0F}',
        '\u{E0041}',
    ] {
        let t = Text::new(&format!("nig{c}ger"));
        assert_eq!(t.runs, plain.runs, "U+{:X} splits the word", c as u32);
        assert!(filter().matches(&format!("n{c}igger")), "U+{:X}", c as u32);
    }
}

#[test]
fn an_allowed_prefix_excuses_only_what_it_matches() {
    let f = filter();
    // Allowed on its own, but not as the start of a longer word with a listed one after it.
    assert!(!f.matches("snigger"));
    assert!(f.matches("sniggernigger"));
    assert!(f.matches("snigger.nigger"));
    assert!(f.matches("sniggerrnigger"));
    assert!(!f.matches("sniggerer"));
}

#[test]
fn an_allowed_whole_word_is_excused_though_a_prefix_would_leave_a_listed_word() {
    let f = Filter::new("!foobar\n!foo*\nbar");
    assert!(!f.matches("foobar"));
    // The prefix alone leaves `bar` behind, as in another word.
    assert!(f.matches("foobarx"));
    assert!(f.matches("bar"));
}

#[test]
fn a_prefix_excuses_every_repeat_of_its_last_letter() {
    let f = Filter::new("!ab*\nbc");
    assert!(!f.matches("abbc"));
    assert!(!f.matches("abbbbc"));
    assert!(f.matches("abbxbc"));
    assert!(f.matches("bc"));
}

#[test]
fn what_an_allowed_prefix_leaves_is_part_of_the_longer_word() {
    // An allow of the rest does not excuse it: the rest is no word of its own.
    let f = Filter::new("!foo*\n!bar\nbar");
    assert!(f.matches("foobar"));
    assert!(!f.matches("bar"));
    // Nor does an allowed prefix of the rest.
    let f = Filter::new("!foo*\n!bar*\nbarx");
    assert!(f.matches("foobarx"));
    assert!(!f.matches("foo"));
    // A whole-word block is a word as written: it does not strike the end of a longer word.
    let f = Filter::new("!foo*\n=bar");
    assert!(!f.matches("foobar"));
    assert!(f.matches("bar"));
    assert!(f.matches("a bar"));
    // A blocked word inside the left-over text still counts, and one inside the allowed part does not.
    let f = Filter::new("!foo*\nbar\noo");
    assert!(f.matches("foobar"));
    assert!(!f.matches("foo"));
}

#[test]
fn the_longest_allowed_prefix_decides_what_is_left_to_scan() {
    let f = Filter::new("!ab*\n!abc*\ncd\nef");
    // `abcd` is covered by `!abc*`; scanning after the shorter `!ab*` would flag `cd`.
    assert!(!f.matches("abcd"));
    // A blocked word after the longest prefix still counts.
    assert!(f.matches("abcef"));
    // An entirely allowed word is not flagged.
    assert!(!f.matches("abc"));
    assert!(!f.matches("ab"));
    // With only the shorter prefix matching, what it leaves is scanned.
    assert!(!f.matches("abxd"));
    assert!(f.matches("abef"));
}

#[test]
fn overlapping_allowed_prefixes_cost_one_scan() {
    // Many overlapping prefixes at the start of a long word each leave a scan of the rest.
    let f = Filter::new("!a*\n!ab*\n!aba*\n!abab*\nzz");
    let text = "ab".repeat(200);
    assert!(!f.matches(&text));
    assert!(f.matches(&format!("{text}zz")));
}
