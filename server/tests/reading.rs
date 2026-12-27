//! Names as sources write them, and what we should understand.

use canapp::catalogue::entry::{Details, Entry, Kind, Technical};
use canapp::catalogue::parse::{Evidence, Facts, Reading, episode_name, read};
use canapp::catalogue::rules::{Quality, Rules};
use canapp::catalogue::text;

fn entry(kind: Kind, name: &str) -> Entry {
    Entry {
        kind,
        remote_id: "1".into(),
        name: name.into(),
        category: None,
        tmdb: None,
        guide: None,
        catchup_days: 0,
        image: None,
        added: None,
        extension: None,
        technical: None,
        details: None,
    }
}

fn facts(e: &Entry) -> Facts {
    match read(e, &Rules::default(), None) {
        Reading::Item(f) => f,
        Reading::Separator => panic!("{} was taken for a separator", e.name),
    }
}

#[test]
fn film_names() {
    for (name, title, year, market) in [
        ("FR | Le Lion (1994)", "Le Lion", Some(1994), Some("fr")),
        ("|FR| Le Lion (1994)", "Le Lion", Some(1994), Some("fr")),
        ("FR |Tempête", "Tempête", None, Some("fr")),
        ("FR | Le Lion | 1994 (1994) (1994)", "Le Lion", Some(1994), Some("fr")),
        ("FR | L&#38;#39;Atelier &amp; le Lion (1994)", "L'Atelier & le Lion", Some(1994), Some("fr")),
        ("[ES] El León (1994) 4K", "El León", Some(1994), Some("es")),
        ("PL - Lew (1994) NAPISY", "Lew", Some(1994), Some("pl")),
        ("FR | L'Honneur : la suite (1998)", "L'Honneur : la suite", Some(1998), Some("fr")),
        ("FR | Le Lion (1994) MULTI - Dolby Atmos", "Le Lion", Some(1994), Some("fr")),
        ("MULTI | Le Lion (1994)", "Le Lion", Some(1994), None),
        ("FR | Le Lion (1994) V.O", "Le Lion", Some(1994), Some("fr")),
        ("Le Lion (4K 2025)", "Le Lion", Some(2025), None),
        // Not prefixes, years or labels: parts of the title.
        ("IT-Crowd", "IT-Crowd", None, None),
        ("M - Eine Stadt (1931)", "M - Eine Stadt", Some(1931), None),
        ("2012 (2009)", "2012", Some(2009), None),
        ("1917", "1917", None, None),
        ("(500) jours (2009)", "(500) jours", Some(2009), None),
        ("4K", "4K", None, None),
        // Other alphabets.
        ("RU | Война и мир (1965)", "Война и мир", Some(1965), Some("ru")),
        ("AR | باب الحديد (1958)", "باب الحديد", Some(1958), Some("ar")),
        ("JP | 東京物語 (1953)", "東京物語", Some(1953), Some("jp")),
        ("IN | मुग़ल-ए-आज़म (1960)", "मुग़ल-ए-आज़म", Some(1960), Some("in")),
    ] {
        let f = facts(&entry(Kind::Movie, name));
        // Compare as text::key does: accents can be written in two ways.
        assert_eq!((text::key(&f.title), f.year, f.market.as_deref()), (text::key(title), year, market), "{name}");
        assert!(!f.key.is_empty(), "{name}");
    }
}

#[test]
fn a_film_without_a_name_says_so() {
    for (name, shown, year) in [("FR |", "FR |", None), ("FR | (2014)", "FR | (2014)", Some(2014))] {
        let f = facts(&entry(Kind::Movie, name));
        assert_eq!((f.key.as_str(), f.title.as_str(), f.year, f.market.as_deref()), ("", shown, year, Some("fr")));
    }
}

#[test]
fn channel_names() {
    for (name, title, quality, event) in [
        ("FR | CHAÎNE UNE UHD", "CHAÎNE UNE", Some(Quality::Uhd), false),
        ("FR | CHAINE ᴴᴰ", "CHAINE", Some(Quality::Hd), false),
        ("FR | CINÉ+ FHD HEVC", "CINÉ+", Some(Quality::Fhd), false),
        ("SP | STADIO 5 |ONLY DURING LIVE MATCHES|", "STADIO 5", None, true),
        ("FR | STADE LIVE 12 SD", "STADE LIVE 12", Some(Quality::Sd), true),
        ("FR | CHAÎNE UNE+ UHD / HDR (DD+)", "CHAÎNE UNE+", Some(Quality::Uhd), false),
        ("FR | LIVE MUSIQUE", "LIVE MUSIQUE", None, false),
        ("FR | CHAÎNE 24", "CHAÎNE 24", None, false),
    ] {
        let f = facts(&entry(Kind::Live, name));
        assert_eq!((f.title.as_str(), f.quality.map(|q| q.0), f.event), (title, quality, event), "{name}");
    }
    for separator in ["▼●★ --- ||FR|| SPORT ||FR|| --- ★●▼", "##### CINÉMA #####", "===== UK ====="] {
        assert_eq!(read(&entry(Kind::Live, separator), &Rules::default(), None), Reading::Separator);
    }
}

#[test]
fn a_channel_from_elsewhere_is_not_from_the_country_of_its_source() {
    for (name, market, title) in [
        ("CHAÎNE UNE HD", "fr", "CHAÎNE UNE"),
        ("CHAÎNE UNE | HD", "fr", "CHAÎNE UNE"),
        ("MULTI | CHAÎNE UNE", "fr", "CHAÎNE UNE"),
        ("UK | CHANNEL ONE", "uk", "CHANNEL ONE"),
        ("DE-4K | KANAL EINS HD", "de", "KANAL EINS"),
        ("CA-FR | CHAÎNE UNE", "ca", "CHAÎNE UNE"),
        ("HINDI | CHANNEL ONE HD", "other", "HINDI | CHANNEL ONE"),
        ("|PERU| CANAL UNO", "other", "PERU| CANAL UNO"),
    ] {
        let Reading::Item(f) = read(&entry(Kind::Live, name), &Rules::default(), Some("fr")) else { panic!("{name}") };
        assert_eq!((f.market.as_deref(), f.title.as_str()), (Some(market), title), "{name}");
    }
}

#[test]
fn technical_details_beat_labels_unless_they_describe_the_cover() {
    let mut e = entry(Kind::Movie, "FR | Le Lion (1994) 4K");
    let mut quality = |width, codec: &str| {
        e.technical = Some(Technical { width: Some(width), video_codec: Some(codec.into()), ..Default::default() });
        facts(&e).quality
    };
    assert_eq!(quality(1920, "h264"), Some((Quality::Fhd, Evidence::Declared)));
    assert_eq!(quality(600, "mjpeg"), Some((Quality::Uhd, Evidence::Label)));
}

#[test]
fn channels_have_a_topic_and_films_have_genres() {
    let topic = |category: &str, name: &str| {
        let e = Entry { category: Some(category.into()), ..entry(Kind::Live, name) };
        facts(&e).genres.into_iter().next()
    };
    assert_eq!(topic("TV ║ SPORTS FR", "FR | STADE").as_deref(), Some("sport"));
    assert_eq!(topic("DE Kinder HD", "KANAL").as_deref(), Some("kids"));
    assert_eq!(topic("TV ║ FRANCE FHD", "FR | CHAÎNE UNE").as_deref(), Some("general"));
    assert_eq!(topic("TV ║ FRANCE FHD", "FR | CHAÎNE INFO").as_deref(), Some("news"));
    assert_eq!(topic("TV ║ SPORTS FR", "FR | VIEUX FILM (24/7)").as_deref(), Some("nonstop"));
    assert_eq!(topic("TV ║ FRANCE RADIO", "FR | ONDES"), None);

    let mut film = Entry { category: Some("|FR| ACTION | AVENTURE ".into()), ..entry(Kind::Movie, "Le Lion") };
    film.details = Some(Details { genres: vec!["Science-Fiction".into(), "Komödie".into()], ..Default::default() });
    assert_eq!(facts(&film).genres.into_iter().collect::<Vec<_>>(), ["action", "adventure", "comedy", "scifi"]);
}

#[test]
fn adult_categories_are_recognised_but_not_titles_that_sound_alike() {
    let adult = |category: &str, name: &str| {
        facts(&Entry { category: Some(category.into()), ..entry(Kind::Movie, name) }).adult
    };
    assert!(adult("FR | ADULTES 18+", "Un film"));
    assert!(!adult("FR | ACTION", "xXx (2002)"));
}

#[test]
fn episode_names_lose_the_series_and_number() {
    for (name, expected) in [
        ("Les Vampires - S01E03 - Le Cryptogramme rouge", Some("Le Cryptogramme rouge")),
        ("FR - Les Vampires (1915) S1 E3", None),
        ("Le Cryptogramme rouge", Some("Le Cryptogramme rouge")),
        ("Épisode 3", None),
        ("Folge 12", None),
    ] {
        assert_eq!(episode_name(name).as_deref(), expected, "{name}");
    }
}
