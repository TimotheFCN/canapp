//! What a person can choose, from what files contain.

use canapp::catalogue::rules::Purpose::{self, *};
use canapp::playback::tracks::{Facts, Listener, Track, tidy_audio, tidy_subtitles};

const FILM: Option<u32> = Some(7200);

fn track(index: usize, language: &str, market: &str, purpose: Purpose, facts: Facts) -> Track {
    let known = |s: &str| (!s.is_empty()).then(|| s.to_owned());
    Track { index, language: known(language), market: known(market), purpose, facts, ..Default::default() }
}

fn text(index: usize, language: &str, market: &str, purpose: Purpose, lines: u32, end: u32) -> Track {
    track(index, language, market, purpose, Facts { lines: Some(lines), end: Some(end), channels: None })
}

fn chosen(tracks: Vec<Track>) -> Vec<(usize, Purpose)> {
    tracks.into_iter().map(|t| (t.index, t.purpose)).collect()
}

#[test]
fn a_sound_is_offered_once_in_its_best_form() {
    let sound = |index, language, market, purpose, channels, end| {
        track(index, language, market, purpose, Facts { channels: Some(channels), end: Some(end), lines: None })
    };
    let tracks = vec![
        sound(1, "fr", "fr", Everything, 2, 7200),
        sound(2, "fr", "fr", Everything, 6, 7200),
        sound(3, "fr", "fr", Everything, 6, 7199),
        sound(4, "fr", "ca", Everything, 6, 7200),
        // Stops in the middle.
        sound(5, "en", "", Everything, 8, 3000),
        sound(6, "en", "", Everything, 2, 7200),
        sound(7, "en", "", Commentary, 2, 7200),
        sound(8, "en", "", Commentary, 2, 7200),
        // Nobody knows whether these are the same.
        sound(9, "", "", Everything, 2, 7200),
        sound(10, "", "", Everything, 2, 7200),
    ];
    let kept: Vec<_> = tidy_audio(tracks, FILM).iter().map(|t| t.index).collect();
    assert_eq!(kept, [2, 4, 6, 7, 8, 9, 10]);
}

#[test]
fn subtitles_are_what_they_contain() {
    let tracks = vec![
        // Only the foreign parts, though nothing says so.
        text(1, "fr", "", Everything, 30, 2000),
        text(2, "fr", "", Everything, 1400, 7000),
        // The same in another format.
        text(3, "fr", "", Everything, 1380, 7000),
        // Everything, though it is called "forced".
        text(4, "de", "", Forced, 1350, 7000),
        // Empty, damaged, and for a commentary.
        text(5, "es", "", Everything, 0, 0),
        text(6, "en", "", Everything, 500, 2500),
        text(7, "en", "", Everything, 1500, 7000),
        text(8, "en", "", Commentary, 1500, 7000),
        text(9, "en", "", Hearing, 1700, 7000),
        // A single line in the first seconds.
        text(10, "en", "", Forced, 1, 2),
        text(11, "it", "", Everything, 1, 2),
    ];
    let expected =
        [(1, Forced), (2, Everything), (4, Everything), (7, Everything), (9, Hearing), (10, Forced), (11, Forced)];
    assert_eq!(chosen(tidy_subtitles(tracks, FILM)), expected);
}

#[test]
fn subtitles_without_facts_keep_their_names() {
    let tracks = ["", "fr", "ca"].into_iter().enumerate();
    let tracks: Vec<_> = tracks.map(|(i, market)| track(i, "fr", market, Everything, Facts::default())).collect();
    // The one that does not say which French is one of the others.
    assert_eq!(chosen(tidy_subtitles(tracks, FILM)), [(1, Everything), (2, Everything)]);
    // A damaged one is better than none.
    assert_eq!(chosen(tidy_subtitles(vec![text(3, "fr", "", Everything, 500, 2500)], FILM)), [(3, Everything)]);
    // A film where little is said.
    let quiet = vec![text(1, "fr", "", Everything, 20, 7000), text(2, "en", "", Everything, 90, 7000)];
    assert_eq!(chosen(tidy_subtitles(quiet, FILM)), [(1, Everything), (2, Everything)]);
}

#[test]
fn a_name_can_tell_the_language() {
    let rules = canapp::catalogue::rules::Rules::default();
    assert_eq!(rules.spoken(&["vfq", "ac3", "2", "0"]), Some("fr"));
    // Not every word is one, and this one is not a language.
    assert_eq!((rules.spoken(&["full"]), rules.spoken(&["surround"])), (None, None));
}

#[test]
fn the_sound_never_depends_on_the_order_of_the_file() {
    let file = |languages: &[&str]| -> Vec<Track> {
        let track = |(index, l): (usize, &&str)| Track {
            index,
            language: Some(l.to_string()).filter(|l| !l.is_empty()),
            ..Default::default()
        };
        languages.iter().enumerate().map(track).collect()
    };
    let heard = |original: bool, spoken: Option<&str>, languages: &[&str]| -> String {
        let person = Listener { language: "fr", market: "fr", original, spoken };
        languages[person.sound(&file(languages), None).unwrap()].to_owned()
    };
    let european = ["de", "en", "es", "fr", "it"];

    // Who likes the original sound hears the language of the film.
    assert_eq!(heard(true, Some("en"), &european), "en");
    assert_eq!(heard(true, Some("de"), &european), "de");
    assert_eq!(heard(true, Some("fr"), &european), "fr");
    // Nobody knows which one it is.
    assert_eq!(heard(true, None, &european), "en");
    assert_eq!(heard(true, None, &["fr", "ja"]), "ja");
    assert_eq!(heard(true, None, &["de", "es", "fr"]), "fr");
    // It is not in the file: something this person understands.
    assert_eq!(heard(true, Some("ja"), &european), "fr");
    assert_eq!(heard(true, Some("ja"), &["fr", ""]), "");
    // Others hear their own language, or failing that the original.
    assert_eq!(heard(false, Some("en"), &european), "fr");
    assert_eq!(heard(false, Some("es"), &["de", "en", "es"]), "es");
    assert_eq!(heard(false, None, &["de", "en"]), "en");
    assert_eq!(heard(false, None, &["de", "es"]), "de");

    // What was chosen before comes first.
    let person = Listener { language: "fr", market: "fr", original: true, spoken: Some("en") };
    assert_eq!(person.sound(&file(&european), Some("it")), Some(4));
}
