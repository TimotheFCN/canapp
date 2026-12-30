//! Who uses this server. Each account has its own password. Most belong to one
//! person; a shared one has a profile for each. A single account, the first,
//! administers the server.

pub mod auth;
pub mod profiles;

use crate::catalogue::text::key;
use crate::store::Store;
use crate::store::matching::rebuild;
use anyhow::{Result, anyhow};
use argon2::Argon2;
use argon2::password_hash::{PasswordHasher, PasswordVerifier};
use rusqlite::types::{FromSql, FromSqlResult, ValueRef};
use rusqlite::{OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

const SHORTEST_PASSWORD: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum AccountKind {
    /// Of the one person who takes care of the server.
    Admin,
    /// Of one person.
    Personal,
    /// Of several people, each with their profile.
    Shared,
}

impl AccountKind {
    fn as_str(self) -> &'static str {
        match self {
            AccountKind::Admin => "admin",
            AccountKind::Personal => "personal",
            AccountKind::Shared => "shared",
        }
    }
}

impl FromSql for AccountKind {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        Ok(match value.as_str()? {
            "admin" => AccountKind::Admin,
            "personal" => AccountKind::Personal,
            _ => AccountKind::Shared,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct Account {
    pub id: i64,
    /// Also typed to sign in.
    pub name: String,
    pub kind: AccountKind,
    /// Whether it may add sources of its own.
    pub may_add_sources: bool,
}

/// What the administrator allows an account.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, ToSchema)]
pub struct Rights {
    /// Its own sources. Those it has already stay.
    pub may_add_sources: bool,
    /// How many screens it may use at once with the sources of the
    /// administrator; as many as they allow if there is none.
    pub screens: Option<u8>,
}

/// An account, for the administrator. The names of its people stay in it.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct AccountCard {
    #[serde(flatten)]
    pub account: Account,
    pub profiles: usize,
    pub devices: usize,
    /// How many sources it added.
    pub sources: usize,
    /// See `Rights`.
    pub screens: Option<u8>,
}

/// A password that was accepted, ready to be stored.
pub struct Hashed(String);

impl Hashed {
    /// Nothing if it is too short.
    pub async fn new(password: String) -> Result<Option<Hashed>> {
        if password.chars().count() < SHORTEST_PASSWORD {
            return Ok(None);
        }
        Hashed::make(password).await.map(Some)
    }

    /// Nothing if it is not four digits.
    pub async fn pin(pin: String) -> Result<Option<Hashed>> {
        if pin.len() != 4 || !pin.bytes().all(|b| b.is_ascii_digit()) {
            return Ok(None);
        }
        Hashed::make(pin).await.map(Some)
    }

    async fn make(secret: String) -> Result<Hashed> {
        // Slow on purpose.
        let hash = tokio::task::spawn_blocking(move || Argon2::default().hash_password(secret.as_bytes()));
        Ok(Hashed(hash.await?.map_err(|e| anyhow!("hashing a password: {e}"))?.to_string()))
    }

    pub async fn is(self, password: String) -> Result<bool> {
        let check = move || Argon2::default().verify_password(password.as_bytes(), self.0.as_str()).is_ok();
        Ok(tokio::task::spawn_blocking(check).await?)
    }

    /// Of no password. Checking it takes as long as another, so that the time
    /// does not tell which accounts exist.
    pub fn nobody() -> Hashed {
        Hashed(format!("$argon2id$v=19$m=19456,t=2,p=1${}${}", "A".repeat(22), "A".repeat(43)))
    }
}

fn account(r: &Row) -> rusqlite::Result<Account> {
    Ok(Account {
        id: r.get("id")?,
        name: r.get("name")?,
        kind: r.get("kind")?,
        may_add_sources: r.get("may_add_sources")?,
    })
}

impl Store {
    /// Every account, without its devices.
    pub fn account_cards(&self) -> Result<Vec<AccountCard>> {
        let mut stmt = self.db.prepare_cached(
            "SELECT *, (SELECT count(*) FROM profile WHERE account_id = account.id) AS profiles,
                 (SELECT count(*) FROM source WHERE account_id = account.id) AS sources
             FROM account ORDER BY id",
        )?;
        let cards = stmt.query_map([], |r| {
            Ok(AccountCard {
                account: account(r)?,
                profiles: r.get("profiles")?,
                devices: 0,
                sources: r.get("sources")?,
                screens: r.get("screens")?,
            })
        })?;
        Ok(cards.collect::<rusqlite::Result<_>>()?)
    }

    /// See `Rights::screens`.
    pub fn screens_of(&self, account: i64) -> Result<Option<u8>> {
        let mut stmt = self.db.prepare_cached("SELECT screens FROM account WHERE id = ?1")?;
        Ok(stmt.query_row([account], |r| r.get(0)).optional()?.flatten())
    }

    /// False if there is no such account. The administrator's has every right.
    pub fn set_rights(&self, account: i64, rights: Rights) -> Result<bool> {
        let sql = "UPDATE account SET may_add_sources = ?2, screens = ?3 WHERE id = ?1 AND kind <> 'admin'";
        let screens = rights.screens.map(|n| n.max(1));
        Ok(self.db.execute(sql, params![account, rights.may_add_sources, screens])? > 0)
    }

    pub fn accounts(&self) -> Result<Vec<Account>> {
        let mut stmt = self.db.prepare_cached("SELECT * FROM account ORDER BY id")?;
        let accounts = stmt.query_map([], account)?;
        Ok(accounts.collect::<rusqlite::Result<_>>()?)
    }

    /// Finds an account as people type its name, and its password.
    pub fn account_named(&self, name: &str) -> Result<Option<(Account, Hashed)>> {
        let mut stmt = self.db.prepare_cached("SELECT * FROM account WHERE key = ?1")?;
        Ok(stmt.query_row([key(name)], |r| Ok((account(r)?, Hashed(r.get("password")?)))).optional()?)
    }

    pub fn password_of(&self, account: i64) -> Result<Option<Hashed>> {
        let mut stmt = self.db.prepare_cached("SELECT password FROM account WHERE id = ?1")?;
        Ok(stmt.query_row([account], |r| r.get(0).map(Hashed)).optional()?)
    }

    /// Nothing if another account has this name, or if it has no letter.
    pub fn add_account(&mut self, name: &str, password: &Hashed, kind: AccountKind) -> Result<Option<Account>> {
        let (name, key) = (name.trim(), key(name));
        if key.is_empty() {
            return Ok(None);
        }
        let tx = self.db.transaction()?;
        let added = tx
            .prepare(
                "INSERT INTO account (name, key, password, kind) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT (key) DO NOTHING RETURNING *",
            )?
            .query_row(params![name, key, password.0, kind.as_str()], account)
            .optional()?;
        if let Some(Account { id, .. }) = &added {
            // What was made for those still to come.
            tx.execute("INSERT INTO access SELECT ?1, source_id FROM access WHERE account_id = 0", [id])?;
            tx.execute("INSERT INTO sight SELECT ?1, scope FROM sight WHERE account_id = 0", [id])?;
        }
        tx.commit()?;
        Ok(added)
    }

    /// False if there is no such account.
    pub fn set_password(&self, account: i64, password: &Hashed) -> Result<bool> {
        let sql = "UPDATE account SET password = ?2 WHERE id = ?1";
        Ok(self.db.execute(sql, params![account, password.0])? > 0)
    }

    /// Nothing if the profile has none.
    pub fn pin_of(&self, profile: i64) -> Result<Option<Hashed>> {
        let mut stmt = self.db.prepare_cached("SELECT pin FROM profile WHERE id = ?1")?;
        Ok(stmt.query_row([profile], |r| r.get::<_, Option<String>>(0)).optional()?.flatten().map(Hashed))
    }

    /// False if the shared account has no such profile.
    pub fn set_pin(&self, account: i64, profile: i64, pin: Option<&Hashed>) -> Result<bool> {
        let sql = "UPDATE profile SET pin = ?3 WHERE id = ?2 AND account_id = ?1
                   AND EXISTS (SELECT 1 FROM account WHERE id = ?1 AND kind = 'shared')";
        Ok(self.db.execute(sql, params![account, profile, pin.map(|p| &p.0)])? > 0)
    }

    /// Lets several people use the account of one person. False if it is not one.
    pub fn share_account(&self, account: i64) -> Result<bool> {
        let sql = "UPDATE account SET kind = 'shared' WHERE id = ?1 AND kind = 'personal'";
        Ok(self.db.execute(sql, [account])? > 0)
    }

    /// Also removes its profiles, devices and sources. The administrator stays.
    pub fn remove_account(&mut self, account: i64) -> Result<bool> {
        let tx = self.db.transaction()?;
        let had_sources = tx.query_row("SELECT count(*) FROM source WHERE account_id = ?1", [account], |r| r.get(0));
        let had_sources = had_sources.map(|n: i64| n > 0)?;
        let removed = tx.execute("DELETE FROM account WHERE id = ?1 AND kind <> 'admin'", [account])? > 0;
        if removed {
            tx.execute("DELETE FROM access WHERE account_id = ?1", [account])?;
            tx.execute("DELETE FROM sight WHERE account_id = ?1", [account])?;
        }
        if removed && had_sources {
            rebuild(&tx, &self.rules)?;
        }
        tx.commit()?;
        Ok(removed)
    }
}
