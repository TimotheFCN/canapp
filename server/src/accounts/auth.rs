//! Who may come in. A device where someone gave the password of an account stays
//! signed in to it. It can let in others that only show a short code, so that
//! nobody has to type a password on a television. The password is asked again
//! before changing what matters.

use crate::accounts::{Account, AccountCard, AccountKind, Hashed, Rights};
use crate::catalogue::Shared;
use crate::catalogue::text::key;
use crate::store::{Store, now};
use anyhow::Result;
use axum::http::{HeaderMap, HeaderValue, header};
use rand::distr::{Alphanumeric, SampleString};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::cmp::Reverse;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use utoipa::ToSchema;

const COOKIE: &str = "canapp";
/// The longest that browsers accept.
const COOKIE_DAYS: u32 = 400;
/// After the password, how long before it is asked again to change things.
const TRUSTED: i64 = 15 * 60;
const CODE_LASTS: Duration = Duration::from_secs(10 * 60);
const CODES_AT_ONCE: usize = 20;
/// Wrong passwords before each new try has to wait.
const FREE_TRIES: u32 = 5;
/// Wrong passwords stop counting after so long.
const FORGOTTEN_AFTER: Duration = Duration::from_secs(3600);
const SEEN_EVERY: i64 = 3600;
/// A profile with a PIN closes after so long without a request.
const OPEN_FOR: Duration = Duration::from_secs(3600);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum DoorState {
    /// There is no account yet: the first person makes the administrator's.
    New,
    Closed,
    Open,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct DoorView {
    pub state: DoorState,
    /// The one this device is signed in to.
    pub account: Option<Account>,
}

#[derive(Deserialize, ToSchema)]
pub struct SignIn {
    pub name: String,
    pub password: String,
}

#[derive(Deserialize, ToSchema)]
pub struct Password {
    pub password: String,
}

/// For a device that wants to come in without a password.
#[derive(Serialize, ToSchema)]
pub struct Code {
    /// To type on a device that is already in.
    pub code: String,
    /// To ask whether that happened. Not to be shown.
    pub secret: String,
}

#[derive(Deserialize, ToSchema)]
pub struct TypedCode {
    pub code: String,
    /// The account to sign the device in to: that of the person by default. Only
    /// the administrator can choose another.
    pub account: Option<i64>,
}

/// A signed-in device.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct Device {
    pub id: i64,
    pub name: String,
    /// Unix seconds.
    pub added: i64,
    pub seen: i64,
    /// The one asking.
    pub here: bool,
}

/// Who sent a request.
#[derive(Clone)]
pub struct Visitor {
    pub device: i64,
    pub account: Account,
    /// The password was given lately.
    pub trusted: bool,
    /// The profile whose PIN was given.
    pub opened: Option<i64>,
}

pub enum Entrance {
    /// The cookie to give to the device.
    Open(HeaderValue),
    Refused(Refused),
    /// For the first account: no name, or a password that is too short.
    NotEnough,
}

pub enum Refused {
    WrongPassword,
    /// Seconds to wait.
    TooManyTries(u64),
}

type Token = [u8; 32];

struct Known {
    account: i64,
    device: Device,
    trusted_until: i64,
    /// A profile whose PIN was given, and when it was last used.
    opened: Option<(i64, Instant)>,
}

/// In memory, because every request asks, even while the catalogue is busy.
struct Inside {
    accounts: HashMap<i64, Account>,
    devices: HashMap<Token, Known>,
}

struct Waiting {
    code: String,
    name: String,
    since: Instant,
    approved: Option<i64>,
}

/// What someone tries to guess.
#[derive(Clone, PartialEq, Eq, Hash)]
enum Lock {
    /// By the name that was typed. One that does not exist closes too: otherwise
    /// it would tell who has an account here.
    Account(String),
    Pin(i64),
}

struct Tries {
    failures: u32,
    not_before: Instant,
}

pub struct Door {
    store: Shared,
    inside: Mutex<Inside>,
    /// By secret.
    waiting: Mutex<HashMap<String, Waiting>>,
    /// One password is checked at a time, so trying many at once is of no use.
    tries: tokio::sync::Mutex<HashMap<Lock, Tries>>,
}

fn digest(token: &str) -> Token {
    Sha256::digest(token.as_bytes()).into()
}

fn token_of(headers: &HeaderMap) -> Option<Token> {
    let cookies = headers.get_all(header::COOKIE).iter().filter_map(|c| c.to_str().ok()).flat_map(|c| c.split(';'));
    let mut ours = cookies.filter_map(|c| c.trim().split_once('=')).filter(|(name, _)| *name == COOKIE);
    ours.next().map(|(_, token)| digest(token))
}

fn cookie(token: &str, headers: &HeaderMap) -> HeaderValue {
    // Behind a secure address, the cookie must never travel in the clear.
    let secure = headers.get("x-forwarded-proto").is_some_and(|p| p == "https");
    let age = COOKIE_DAYS * 86400;
    let end = if secure { "; Secure" } else { "" };
    let text = format!("{COOKIE}={token}; Path=/; Max-Age={age}; HttpOnly; SameSite=Lax{end}");
    text.parse().expect("only letters and digits")
}

/// "Firefox, Windows" or "Canapp, Android TV". Only names, which are the same in every language.
fn device_name(headers: &HeaderMap) -> String {
    let agent = headers.get(header::USER_AGENT).and_then(|a| a.to_str().ok()).unwrap_or("");
    // The first match counts: browsers also name those they resemble.
    let first = |names: &[(&str, &'static str)]| names.iter().find(|(sign, _)| agent.contains(sign)).map(|(_, n)| *n);
    let browser = first(&[
        ("Canapp/", "Canapp"),
        ("SamsungBrowser", "Samsung Internet"),
        ("Edg", "Edge"),
        ("OPR/", "Opera"),
        ("Firefox", "Firefox"),
        ("FxiOS", "Firefox"),
        ("CriOS", "Chrome"),
        ("Chrome", "Chrome"),
        ("Safari", "Safari"),
    ]);
    let system = first(&[
        ("Tizen", "Samsung TV"),
        ("Web0S", "LG TV"),
        ("iPhone", "iPhone"),
        ("iPad", "iPad"),
        ("Apple TV", "Apple TV"),
        ("Android TV", "Android TV"),
        ("Android", "Android"),
        ("Windows", "Windows"),
        ("Macintosh", "Mac"),
        ("CrOS", "Chromebook"),
        ("Linux", "Linux"),
    ]);
    let names: Vec<&str> = [browser, system].into_iter().flatten().collect();
    if names.is_empty() { "?".to_owned() } else { names.join(", ") }
}

impl Door {
    pub fn new(store: Shared) -> Result<Door> {
        let inside = {
            let store = store.read();
            let accounts = store.accounts()?.into_iter().map(|a| (a.id, a)).collect();
            Inside { accounts, devices: store.devices()? }
        };
        Ok(Door { store, inside: Mutex::new(inside), waiting: Mutex::default(), tries: Default::default() })
    }

    /// Who sent these headers, if the device is signed in.
    pub fn visitor(&self, headers: &HeaderMap) -> Option<Visitor> {
        let token = token_of(headers)?;
        let mut inside = self.inside.lock().unwrap();
        let Inside { accounts, devices } = &mut *inside;
        let known = devices.get_mut(&token)?;
        let account = accounts.get(&known.account)?.clone();
        known.opened = known.opened.filter(|(_, used)| used.elapsed() < OPEN_FOR).map(|(id, _)| (id, Instant::now()));
        let opened = known.opened.map(|(id, _)| id);
        let visitor = Visitor { device: known.device.id, account, trusted: known.trusted_until > now(), opened };
        if known.device.seen < now() - SEEN_EVERY {
            known.device.seen = now();
            // The catalogue can be busy for seconds: nobody waits for this.
            let (store, device) = (self.store.clone(), visitor.device);
            tokio::spawn(async move {
                if let Err(e) = store.write(move |store| store.device_seen(device)).await {
                    eprintln!("remembering a visit: {e:#}");
                }
            });
        }
        Some(visitor)
    }

    pub fn look(&self, headers: &HeaderMap) -> DoorView {
        let account = self.visitor(headers).map(|v| v.account);
        let state = match account {
            Some(_) => DoorState::Open,
            None if self.inside.lock().unwrap().accounts.is_empty() => DoorState::New,
            None => DoorState::Closed,
        };
        DoorView { state, account }
    }

    /// Compares a password or a PIN with the right one.
    async fn check(&self, lock: Lock, hash: Hashed, password: String) -> Result<Option<Refused>> {
        let mut all = self.tries.lock().await;
        all.retain(|_, tries| tries.not_before.elapsed() < FORGOTTEN_AFTER);
        let tries = all.entry(lock.clone()).or_insert_with(|| Tries { failures: 0, not_before: Instant::now() });
        let wait = tries.not_before.saturating_duration_since(Instant::now());
        if !wait.is_zero() {
            return Ok(Some(Refused::TooManyTries(wait.as_secs() + 1)));
        }
        if hash.is(password).await? {
            all.remove(&lock);
            return Ok(None);
        }
        tries.failures += 1;
        if let Some(over) = tries.failures.checked_sub(FREE_TRIES) {
            tries.not_before = Instant::now() + Duration::from_secs(5 << over.min(4));
        }
        Ok(Some(Refused::WrongPassword))
    }

    /// Signs the device in. The first person makes the administrator's account.
    pub async fn enter(&self, who: SignIn, headers: &HeaderMap) -> Result<Entrance> {
        let is_new = self.inside.lock().unwrap().accounts.is_empty();
        let account = if is_new {
            let Some(hash) = Hashed::new(who.password).await? else { return Ok(Entrance::NotEnough) };
            match self.add_account(who.name, hash, AccountKind::Admin).await? {
                Some(account) => account.id,
                None => return Ok(Entrance::NotEnough),
            }
        } else {
            let found = self.store.read().account_named(&who.name)?;
            let (account, hash) = found.map_or((None, Hashed::nobody()), |(a, hash)| (Some(a.id), hash));
            match (self.check(Lock::Account(key(&who.name)), hash, who.password).await?, account) {
                (None, Some(account)) => account,
                (refused, _) => return Ok(Entrance::Refused(refused.unwrap_or(Refused::WrongPassword))),
            }
        };
        // It may have been signed in to another account.
        if let Some(before) = self.visitor(headers) {
            self.dismiss(before.account.id, before.device).await?;
        }
        Ok(Entrance::Open(self.admit(account, device_name(headers), now() + TRUSTED, headers).await?))
    }

    /// Allows changes for a while.
    pub async fn trust(&self, visitor: &Visitor, password: String) -> Result<Option<Refused>> {
        let hash = self.store.read().password_of(visitor.account.id)?.unwrap_or_else(Hashed::nobody);
        let refused = self.check(Lock::Account(key(&visitor.account.name)), hash, password).await?;
        if refused.is_none() {
            let mut inside = self.inside.lock().unwrap();
            for known in inside.devices.values_mut().filter(|k| k.device.id == visitor.device) {
                known.trusted_until = now() + TRUSTED;
            }
        }
        Ok(refused)
    }

    /// Lets this device use a profile, if the PIN is right.
    pub async fn open(&self, visitor: &Visitor, profile: i64, pin: String) -> Result<Option<Refused>> {
        let hash = self.store.read().pin_of(profile)?;
        if let Some(hash) = hash
            && let Some(refused) = self.check(Lock::Pin(profile), hash, pin).await?
        {
            return Ok(Some(refused));
        }
        self.set_opened(visitor, Some(profile));
        Ok(None)
    }

    /// The person leaves: whoever comes next needs the PIN.
    pub fn close(&self, visitor: &Visitor) {
        self.set_opened(visitor, None);
    }

    pub fn set_opened(&self, visitor: &Visitor, profile: Option<i64>) {
        let mut inside = self.inside.lock().unwrap();
        for known in inside.devices.values_mut().filter(|k| k.device.id == visitor.device) {
            known.opened = profile.map(|id| (id, Instant::now()));
        }
    }

    async fn admit(&self, account: i64, name: String, trusted_until: i64, headers: &HeaderMap) -> Result<HeaderValue> {
        let token = Alphanumeric.sample_string(&mut rand::rng(), 43);
        let kept = digest(&token);
        let device = self.store.write(move |store| store.add_device(account, &kept, &name)).await?;
        self.inside.lock().unwrap().devices.insert(kept, Known { account, device, trusted_until, opened: None });
        Ok(cookie(&token, headers))
    }

    /// A code for a device that wants to come in.
    pub fn ask(&self, headers: &HeaderMap) -> Code {
        let mut waiting = self.waiting.lock().unwrap();
        waiting.retain(|_, w| w.since.elapsed() < CODE_LASTS);
        while waiting.len() >= CODES_AT_ONCE {
            let oldest = waiting.iter().min_by_key(|(_, w)| w.since).map(|(secret, _)| secret.clone());
            waiting.remove(&oldest.expect("there are some"));
        }
        let code = loop {
            let code = format!("{:06}", rand::random_range(0..1_000_000));
            if waiting.values().all(|w| w.code != code) {
                break code;
            }
        };
        let secret = Alphanumeric.sample_string(&mut rand::rng(), 43);
        let one = Waiting { code: code.clone(), name: device_name(headers), since: Instant::now(), approved: None };
        waiting.insert(secret.clone(), one);
        Code { code, secret }
    }

    /// Lets the device that shows this code in to an account. Its name, or
    /// nothing if there is no such code or account.
    pub fn approve(&self, code: &str, account: i64) -> Option<String> {
        if !self.inside.lock().unwrap().accounts.contains_key(&account) {
            return None;
        }
        let digits: String = code.chars().filter(|c| !c.is_whitespace()).collect();
        let mut waiting = self.waiting.lock().unwrap();
        let one = waiting.values_mut().find(|w| w.code == digits && w.since.elapsed() < CODE_LASTS)?;
        one.approved = Some(account);
        Some(one.name.clone())
    }

    /// The cookie, once the code was approved: `Some(None)` until then. Nothing
    /// if the code is too old.
    pub async fn collect(&self, secret: &str, headers: &HeaderMap) -> Result<Option<Option<HeaderValue>>> {
        let (account, name) = {
            let mut waiting = self.waiting.lock().unwrap();
            match waiting.get(secret).filter(|w| w.since.elapsed() < CODE_LASTS) {
                None => return Ok(None),
                Some(Waiting { approved: None, .. }) => return Ok(Some(None)),
                Some(Waiting { approved: Some(account), name, .. }) => {
                    let who = (*account, name.clone());
                    waiting.remove(secret);
                    who
                }
            }
        };
        Ok(Some(Some(self.admit(account, name, 0, headers).await?)))
    }

    /// Those of the visitor's account, theirs first, then the last used.
    pub fn devices(&self, visitor: &Visitor) -> Vec<Device> {
        let inside = self.inside.lock().unwrap();
        let ours = inside.devices.values().filter(|k| k.account == visitor.account.id);
        let mut all: Vec<Device> =
            ours.map(|k| Device { here: k.device.id == visitor.device, ..k.device.clone() }).collect();
        all.sort_by_key(|d| (!d.here, Reverse(d.seen), d.id));
        all
    }

    /// Signs a device out. False if the account has no such device.
    pub async fn dismiss(&self, account: i64, device: i64) -> Result<bool> {
        let removed = self.store.write(move |store| store.remove_device(account, device)).await?;
        self.inside.lock().unwrap().devices.retain(|_, k| k.account != account || k.device.id != device);
        Ok(removed)
    }

    pub fn accounts(&self) -> Result<Vec<AccountCard>> {
        let mut cards = self.store.read().account_cards()?;
        let inside = self.inside.lock().unwrap();
        for card in &mut cards {
            card.devices = inside.devices.values().filter(|k| k.account == card.account.id).count();
        }
        Ok(cards)
    }

    /// Nothing if the name is taken or empty.
    pub async fn add_account(&self, name: String, password: Hashed, kind: AccountKind) -> Result<Option<Account>> {
        let added = self.store.write(move |store| store.add_account(&name, &password, kind)).await?;
        if let Some(account) = &added {
            self.inside.lock().unwrap().accounts.insert(account.id, account.clone());
        }
        Ok(added)
    }

    /// False if there is no such account, or if it is the administrator's.
    pub async fn set_rights(&self, id: i64, rights: Rights) -> Result<bool> {
        let set = self.store.write(move |store| store.set_rights(id, rights)).await?;
        if set && let Some(account) = self.inside.lock().unwrap().accounts.get_mut(&id) {
            account.may_add_sources = rights.may_add_sources;
        }
        Ok(set)
    }

    pub async fn share_account(&self, id: i64) -> Result<bool> {
        let shared = self.store.write(move |store| store.share_account(id)).await?;
        if shared && let Some(account) = self.inside.lock().unwrap().accounts.get_mut(&id) {
            account.kind = AccountKind::Shared;
        }
        Ok(shared)
    }

    /// Gives an account another password and signs its devices out.
    pub async fn reset_account(&self, id: i64, password: Hashed) -> Result<bool> {
        let reset = move |store: &mut Store| {
            store.remove_devices(id)?;
            store.set_password(id, &password)
        };
        let known = self.store.write(reset).await?;
        self.inside.lock().unwrap().devices.retain(|_, k| k.account != id);
        Ok(known)
    }

    /// False for the administrator's.
    pub async fn remove_account(&self, id: i64) -> Result<bool> {
        let removed = self.store.write(move |store| store.remove_account(id)).await?;
        if removed {
            let mut inside = self.inside.lock().unwrap();
            inside.accounts.remove(&id);
            inside.devices.retain(|_, k| k.account != id);
        }
        Ok(removed)
    }
}

impl Store {
    fn devices(&self) -> Result<HashMap<Token, Known>> {
        let mut stmt = self.db.prepare("SELECT token, account_id, id, name, added, seen FROM device")?;
        let devices = stmt.query_map([], |r| {
            let device = Device { id: r.get(2)?, name: r.get(3)?, added: r.get(4)?, seen: r.get(5)?, here: false };
            Ok((r.get(0)?, Known { account: r.get(1)?, device, trusted_until: 0, opened: None }))
        })?;
        Ok(devices.collect::<rusqlite::Result<_>>()?)
    }

    fn add_device(&self, account: i64, token: &Token, name: &str) -> Result<Device> {
        let time = now();
        self.db.execute(
            "INSERT INTO device (account_id, token, name, added, seen) VALUES (?1, ?2, ?3, ?4, ?4)",
            params![account, token, name, time],
        )?;
        Ok(Device { id: self.db.last_insert_rowid(), name: name.to_owned(), added: time, seen: time, here: false })
    }

    fn device_seen(&self, id: i64) -> Result<()> {
        self.db.execute("UPDATE device SET seen = ?2 WHERE id = ?1", [id, now()])?;
        Ok(())
    }

    fn remove_device(&self, account: i64, id: i64) -> Result<bool> {
        Ok(self.db.execute("DELETE FROM device WHERE account_id = ?1 AND id = ?2", [account, id])? > 0)
    }

    fn remove_devices(&self, account: i64) -> Result<()> {
        self.db.execute("DELETE FROM device WHERE account_id = ?1", [account])?;
        Ok(())
    }
}
