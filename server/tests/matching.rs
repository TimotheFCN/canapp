//! Rules that must hold whatever a source sends.

use canapp::catalogue::entry::Kind;
use canapp::catalogue::identify::{Doubt, Identity, Known, Reference, titles};
use canapp::catalogue::parse::Facts;
use canapp::catalogue::text;
use proptest::prelude::*;

fn facts(title: &str, year: Option<u16>) -> Facts {
    Facts {
        title: title.into(),
        key: text::key(title),
        year,
        market: None,
        quality: None,
        hdr: None,
        subtitled: false,
        multi_audio: false,
        event: false,
        adult: false,
        genres: Default::default(),
    }
}

fn identities(entries: &[(&str, u16, u32)], reference: &Reference) -> Vec<Identity> {
    let facts: Vec<_> = entries.iter().map(|(t, y, _)| facts(t, Some(*y))).collect();
    let claims: Vec<_> = facts.iter().zip(entries).map(|(f, e)| (f, Some(e.2))).collect();
    titles(Kind::Movie, &claims, reference).into_iter().map(|m| m.identity).collect()
}

#[test]
fn a_film_with_the_id_of_another_joins_its_own() {
    let entries = [
        ("Le Roi lion", 1994, 8587),
        ("Le Roi lion", 1994, 504949),
        ("Le Roi", 2019, 504949),
        ("Le Roi", 2019, 504949),
    ];
    let right = Identity::Tmdb(Kind::Movie, 8587);
    let king = Identity::Tmdb(Kind::Movie, 504949);
    assert_eq!(identities(&entries, &Reference::default()), [right.clone(), right.clone(), king.clone(), king]);

    // Alone, the wrong entry can only be recognised with metadata.
    let known = |tmdb, titles: &[&str], year| Known {
        kind: Kind::Movie,
        tmdb,
        titles: titles.iter().map(|t| t.to_string()).collect(),
        year: Some(year),
        about: Default::default(),
    };
    let reference =
        [known(8587, &["Le Roi lion", "The Lion King"], 1994), known(504949, &["Le Roi", "The King"], 2019)]
            .into_iter()
            .collect();
    assert_eq!(identities(&entries[1..2], &reference), [right]);
}

#[test]
fn remakes_and_namesakes_stay_apart() {
    // A remake with the ID of the original.
    let remake = identities(&[("Dune", 1984, 1), ("Dune", 1984, 1), ("Dune", 2021, 1)], &Reference::default());
    assert_ne!(remake[0], remake[2]);
    // Two different films with the same name and year, both with their own ID.
    let namesakes = identities(&[("Alone", 2020, 1), ("Alone", 2020, 2)], &Reference::default());
    assert_ne!(namesakes[0], namesakes[1]);
}

#[test]
fn an_exact_name_and_year_beats_an_id_that_is_only_close() {
    let known = |tmdb, titles: &[&str], year| Known {
        kind: Kind::Movie,
        tmdb,
        titles: titles.iter().map(|t| t.to_string()).collect(),
        year: Some(year),
        about: Default::default(),
    };
    let film = |id| Identity::Tmdb(Kind::Movie, id);
    let mut reference: Reference = [
        known(1, &["Dark Water"], 2002),
        known(2, &["Dark Water"], 2005),
        known(3, &["Alone"], 2020),
        known(4, &["Alone", "Seule"], 2020),
        known(5, &["Le Chant du loup", "The Wolf's Call"], 2019),
    ]
    .into_iter()
    .collect();
    reference.insert(Kind::Movie, 9, None);
    let entries = [
        ("Dark Water", 2002, 2),
        // Both IDs are right, so nothing is merged; an ID that does not exist
        // cannot say which one it is.
        ("Alone", 2020, 3),
        ("Alone", 2020, 4),
        ("Alone", 2020, 9),
        // The year of another country.
        ("The Wolf's Call", 2020, 5),
    ];
    let unclear = Identity::Name(Kind::Movie, "alone".into(), Some(2020));
    assert_eq!(identities(&entries, &reference), [film(1), film(3), film(4), unclear, film(5)]);
}

const NAMES: [&str; 8] = ["Le Lion", "Le Lion 2", "The Lion", "Lion", "Zorro", "Le Signe de Zorro", "東京", "Война"];

prop_compose! {
    fn some_entry()(name in 0..NAMES.len(), year in prop::option::of(1990u16..2000), id in prop::option::of(1u32..5))
        -> (usize, Option<u16>, Option<u32>) { (name, year, id) }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(3000))]

    #[test]
    fn clearly_different_entries_are_never_merged(entries in prop::collection::vec(some_entry(), 1..14), seed in any::<u64>()) {
        let all: Vec<_> = entries.iter().map(|(n, y, id)| (facts(NAMES[*n], *y), *id)).collect();
        let claims: Vec<_> = all.iter().map(|(f, id)| (f, *id)).collect();
        let found = titles(Kind::Movie, &claims, &Reference::default());
        prop_assert_eq!(found.len(), claims.len());

        // Every entry agrees with the most common description of its title, so
        // two members are at most twice the largest accepted year gap apart.
        for (i, a) in found.iter().enumerate() {
            for (j, b) in found.iter().enumerate().skip(i + 1) {
                if a.identity == b.identity && !text::similar(&all[i].0.key, &all[j].0.key) {
                    let gap = all[i].0.year.zip(all[j].0.year).map(|(x, y)| x.abs_diff(y));
                    prop_assert!(gap.is_none_or(|g| g <= 4), "{:?} with {:?}", all[i], all[j]);
                    prop_assert!(gap.is_some() || a.doubt == Some(Doubt::OtherTitle) || b.doubt == Some(Doubt::OtherTitle)
                        || all[i].0.year.is_none() || all[j].0.year.is_none());
                }
            }
        }

        // The order in which a source lists things changes nothing.
        let mut order: Vec<usize> = (0..claims.len()).collect();
        let mut state = seed | 1;
        for i in (1..order.len()).rev() {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            order.swap(i, (state >> 33) as usize % (i + 1));
        }
        let shuffled: Vec<_> = order.iter().map(|&i| claims[i]).collect();
        let again = titles(Kind::Movie, &shuffled, &Reference::default());
        for (position, &i) in order.iter().enumerate() {
            prop_assert_eq!(&again[position], &found[i]);
        }
    }
}
