//! Signing in, for the tests that talk to a server.

#![allow(dead_code)]

use reqwest::header::{COOKIE, HeaderMap, SET_COOKIE};
use reqwest::{Client, Response};
use serde_json::{Value, json};

pub const SECRET: &str = "quiet orchard";

/// A device, with the cookie it was given.
pub fn device(answer: &Response) -> Client {
    let cookie = answer.headers()[SET_COOKIE].to_str().unwrap().split(';').next().unwrap();
    let headers = HeaderMap::from_iter([(COOKIE, cookie.parse().unwrap())]);
    Client::builder().default_headers(headers).build().unwrap()
}

/// Signs a new device in; the first makes the administrator's account.
pub async fn enter(address: &str, name: &str, password: &str) -> Client {
    let body = json!({"name": name, "password": password});
    let answer = Client::new().post(format!("{address}/api/door")).json(&body).send().await.unwrap();
    assert_eq!(answer.status(), 204);
    device(&answer)
}

pub async fn add_account(address: &str, admin: &Client, name: &str, shared: bool) -> i64 {
    let body = json!({"name": name, "password": SECRET, "shared": shared});
    let answer = admin.post(format!("{address}/api/accounts")).json(&body).send().await.unwrap();
    assert_eq!(answer.status(), 200);
    answer.json::<Value>().await.unwrap()["id"].as_i64().unwrap()
}

pub fn person(name: &str) -> Value {
    json!({"name": name, "colour": 0, "language": "fr", "market": "fr"})
}

/// The answer's status, and the profile's ID.
pub async fn add_person(address: &str, account: &Client, person: Value) -> (u16, Option<i64>) {
    let answer = account.post(format!("{address}/api/profiles")).json(&person).send().await.unwrap();
    let status = answer.status().as_u16();
    (status, answer.json::<Value>().await.ok().and_then(|p| p["id"].as_i64()))
}

/// Signs in with a code: asks for one, lets `approve` type it, and comes in.
pub async fn enter_with_code(address: &str, approver: &Client, account: Option<i64>) -> Result<Client, u16> {
    let new = Client::new();
    let asked = new.post(format!("{address}/api/door/code")).send().await.unwrap().json::<Value>().await.unwrap();
    let collect = format!("{address}/api/door/code/{}", asked["secret"].as_str().unwrap());
    assert_eq!(new.post(&collect).send().await.unwrap().status(), 202, "nobody typed it yet");
    let body = json!({"code": asked["code"], "account": account});
    let approved = approver.post(format!("{address}/api/devices")).json(&body).send().await.unwrap().status();
    let answer = new.post(&collect).send().await.unwrap();
    if !approved.is_success() {
        assert_eq!(answer.status(), 202);
        return Err(approved.as_u16());
    }
    assert_eq!(answer.status(), 204);
    assert_eq!(new.post(&collect).send().await.unwrap().status(), 404, "a code is for one device");
    Ok(device(&answer))
}
