//! The streaming platforms of each country, and which of our titles they offer.
//! It says where a film or series comes from, and lets people browse by it.

use crate::catalogue::entry::Kind;
use crate::catalogue::identify::Identity;
use crate::catalogue::text;
use crate::metadata::tmdb::{Client, Provider};
use crate::metadata::{Metadata, each};
use crate::store::{DAY, Store, json, now};
use anyhow::Result;
use futures_util::FutureExt;
use rusqlite::{OptionalExtension, params};
use serde::Serialize;
use std::collections::BTreeSet;
use utoipa::ToSchema;

/// A country has a hundred platforms. People know a few.
const SHOWN: usize = 12;
/// Among these, being well known in the country counts too.
const POPULAR: usize = 16;
const ASK_AGAIN: i64 = 7 * DAY;
const KINDS: [Kind; 2] = [Kind::Movie, Kind::Series];

#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct Platform {
    pub id: u32,
    pub name: String,
    /// A square picture.
    pub logo: Option<String>,
}

/// One platform, whichever way people pay for it.
struct Group {
    platform: Platform,
    members: Vec<u32>,
    /// Where the service puts it in this country.
    place: u32,
}

impl Metadata {
    /// Learns what the platforms offer in the countries of the people here.
    pub(crate) async fn learn_offers(&self, service: &Client) -> Result<()> {
        let regions = self.store().read().regions()?;
        for region in regions {
            if self.store().read().list_is_old(&format!("platforms {region}"), ASK_AGAIN)? {
                self.choose_platforms(service, &region).await?;
            }
            loop {
                let next = self.store().read().unknown_offer(&region)?;
                let Some((platform, members)) = next else { break };
                let mut offers = Vec::new();
                for kind in KINDS {
                    let first = service.offers(kind, &region, &members, 1).await?;
                    let more =
                        each((2..=first.pages).collect(), |page| service.offers(kind, &region, &members, page).boxed());
                    let ids = std::iter::once(first).chain(more.await?).flat_map(|page| page.ids);
                    offers.extend(ids.map(|id| Identity::Tmdb(kind, id).to_string()));
                }
                let region = region.clone();
                self.store().write(move |store| store.save_offers(&region, platform, &offers)).await?;
            }
        }
        Ok(())
    }

    /// Finds the platforms people care about most: by how popular the first
    /// things they offer are, and by how well known they are in the country, for
    /// those that offer few titles. Nobody has to keep a list for each country.
    async fn choose_platforms(&self, service: &Client, region: &str) -> Result<()> {
        let providers = service.providers(region).await?;
        let groups = self.store().read().group_platforms(region, providers);
        let rated = each(groups, |group| {
            let rate = async move {
                let mut popularity = 0.0;
                for kind in KINDS {
                    popularity += service.offers(kind, region, &group.members, 1).await?.popularity;
                }
                Ok((popularity, group))
            };
            rate.boxed()
        });
        let mut rated = rated.await?;
        rated.retain(|(popularity, _)| *popularity > 0.0);
        rated.sort_by(|(a, _), (b, _)| b.total_cmp(a));
        rated.truncate(POPULAR);
        let mut ranked: Vec<_> = rated.into_iter().map(|(_, group)| group).enumerate().collect();
        ranked.sort_by_key(|(_, group)| group.place);
        let mut ranked: Vec<_> =
            ranked.into_iter().enumerate().map(|(known, (popular, group))| (2 * popular + known, group)).collect();
        ranked.sort_by_key(|(rank, _)| *rank);
        let best = ranked.into_iter().take(SHOWN).map(|(_, group)| group).collect();
        let region = region.to_owned();
        self.store().write(move |store| store.save_platforms(&region, best)).await
    }
}

impl Store {
    /// The countries of the people here.
    fn regions(&self) -> Result<BTreeSet<String>> {
        let mut stmt = self.db.prepare("SELECT DISTINCT market FROM profile")?;
        let markets = stmt.query_map([], |r| r.get::<_, String>(0))?;
        markets.map(|m| Ok(self.rules.region(&m?))).collect()
    }

    fn group_platforms(&self, region: &str, providers: Vec<Provider>) -> Vec<Group> {
        let mut groups: Vec<Group> = Vec::new();
        for p in providers {
            let Some(name) = self.rules.platform(&p.name) else { continue };
            // The shortest name is the platform itself, not a way to pay for it.
            let itself = text::key(&p.name) == text::key(&name);
            let place = p.places.get(region).copied().unwrap_or(u32::MAX);
            match groups.iter_mut().find(|g| text::key(&g.platform.name) == text::key(&name)) {
                Some(group) => {
                    group.members.push(p.id);
                    group.place = group.place.min(place);
                    if itself {
                        group.platform = Platform { id: p.id, name, logo: p.logo };
                    }
                }
                None => groups.push(Group {
                    members: vec![p.id],
                    place,
                    platform: Platform { id: p.id, name, logo: p.logo },
                }),
            }
        }
        groups
    }

    fn save_platforms(&mut self, region: &str, groups: Vec<Group>) -> Result<()> {
        let tx = self.db.transaction()?;
        let kept: Vec<u32> = groups.iter().map(|g| g.platform.id).collect();
        let kept = serde_json::to_string(&kept)?;
        for (table, column) in [("platform", "id"), ("offer", "platform")] {
            tx.execute(
                &format!("DELETE FROM {table} WHERE region = ?1 AND {column} NOT IN (SELECT value FROM json_each(?2))"),
                params![region, kept],
            )?;
        }
        for (position, Group { platform, members, .. }) in groups.iter().enumerate() {
            tx.execute(
                "INSERT INTO platform (region, id, name, logo, members, position) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT (region, id) DO UPDATE SET name = ?3, logo = ?4, members = ?5, position = ?6",
                params![region, platform.id, platform.name, platform.logo, serde_json::to_string(members)?, position],
            )?;
        }
        tx.commit()?;
        self.save_list(&format!("platforms {region}"), &[])
    }

    /// A platform whose offers are unknown or old, and its numbers.
    fn unknown_offer(&self, region: &str) -> Result<Option<(u32, Vec<u32>)>> {
        let mut stmt = self.db.prepare_cached(
            "SELECT id, members FROM platform WHERE region = ?1 AND coalesce(fetched, 0) < ?2 ORDER BY position LIMIT 1",
        )?;
        let found = stmt.query_row(params![region, now() - ASK_AGAIN], |r| Ok((r.get(0)?, r.get::<_, String>(1)?)));
        found.optional()?.map(|(id, members)| Ok((id, json(&members)?))).transpose()
    }

    fn save_offers(&mut self, region: &str, platform: u32, titles: &[String]) -> Result<()> {
        let tx = self.db.transaction()?;
        tx.execute("DELETE FROM offer WHERE region = ?1 AND platform = ?2", params![region, platform])?;
        {
            // Pages move while they are read, and repeat titles.
            let sql = "INSERT OR IGNORE INTO offer (region, platform, title_id, rank) VALUES (?1, ?2, ?3, ?4)";
            let mut put = tx.prepare(sql)?;
            for (rank, title) in titles.iter().enumerate() {
                put.execute(params![region, platform, title, rank])?;
            }
        }
        tx.execute("UPDATE platform SET fetched = ?3 WHERE region = ?1 AND id = ?2", params![region, platform, now()])?;
        tx.commit()?;
        Ok(())
    }

    pub fn order_platforms(&self, profile: i64, order: &[u32]) -> Result<()> {
        let order = serde_json::to_string(order)?;
        self.db.execute("UPDATE profile SET platforms = ?2 WHERE id = ?1", params![profile, order])?;
        Ok(())
    }

    /// The platforms of a person's country that offer something they can watch,
    /// in their own order. Others follow, the best known first.
    pub fn platforms(&self, profile: i64, kind: Option<Kind>) -> Result<Vec<Platform>> {
        self.some_platforms(
            "FROM platform p WHERE p.region = ?1 AND EXISTS
                 (SELECT 1 FROM offer o CROSS JOIN title t ON t.id = o.title_id
                  WHERE o.region = p.region AND o.platform = p.id AND NOT t.adult AND (?2 IS NULL OR t.kind = ?2))
             ORDER BY (SELECT mine.key FROM json_each((SELECT platforms FROM profile WHERE id = ?3)) mine
                       WHERE mine.value = p.id) NULLS LAST, p.position",
            params![self.region_of(profile)?, kind.map(Kind::as_str), profile],
        )
    }

    /// Those that offer this title.
    pub(crate) fn platforms_of(&self, profile: i64, title_id: &str) -> Result<Vec<Platform>> {
        self.some_platforms(
            "FROM offer o JOIN platform p ON p.region = o.region AND p.id = o.platform
             WHERE o.region = ?1 AND o.title_id = ?2 ORDER BY p.position",
            params![self.region_of(profile)?, title_id],
        )
    }

    fn some_platforms(&self, from: &str, values: impl rusqlite::Params) -> Result<Vec<Platform>> {
        let mut stmt = self.db.prepare_cached(&format!("SELECT p.id, p.name, p.logo {from}"))?;
        let found = stmt.query_map(values, |r| Ok(Platform { id: r.get(0)?, name: r.get(1)?, logo: r.get(2)? }))?;
        Ok(found.collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn region_of(&self, profile: i64) -> Result<String> {
        let mut stmt = self.db.prepare_cached("SELECT market FROM profile WHERE id = ?1")?;
        let market: Option<String> = stmt.query_row([profile], |r| r.get(0)).optional()?;
        Ok(self.rules.region(&market.unwrap_or_default()))
    }
}
