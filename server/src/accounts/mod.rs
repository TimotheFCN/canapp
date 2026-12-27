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
}

/// An account, for the administrator.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct AccountCard {
    #[serde(flatten)]
    pub account: Account,
    /// Names of its profiles.
    pub people: Vec<String>,
    pub devices: usize,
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
    Ok(Account { id: r.get("id")?, name: r.get("name")?, kind: r.get("kind")? })
}

impl Store {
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
    pub fn add_account(&self, name: &str, password: &Hashed, kind: AccountKind) -> Result<Option<Account>> {
        let (name, key) = (name.trim(), key(name));
        if key.is_empty() {
            return Ok(None);
        }
        let added = self.db.execute(
            "INSERT INTO account (name, key, password, kind) VALUES (?1, ?2, ?3, ?4) ON CONFLICT (key) DO NOTHING",
            params![name, key, password.0, kind.as_str()],
        )?;
        Ok((added > 0).then(|| Account { id: self.db.last_insert_rowid(), name: name.to_owned(), kind }))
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
        if removed && had_sources {
            rebuild(&tx, &self.rules)?;
        }
        tx.commit()?;
        Ok(removed)
    }
}
