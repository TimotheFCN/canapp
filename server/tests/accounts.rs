//! Who can sign in, and what each account can reach.

mod home;

use canapp::api::{App, description, router};
use canapp::catalogue::rules::Rules;
use canapp::catalogue::{Catalogue, Shared};
use canapp::store::Store;
use home::{SECRET, add_account, add_person, enter, enter_with_code, person};
use reqwest::{Client, Method};
use serde_json::{Value, json};

async fn serve(store: &Shared) -> String {
    let app = App::new(store.clone(), "http://127.0.0.1:1").await.unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, router(app, None)).await });
    address
}

async fn server() -> String {
    serve(&Catalogue::new(Store::temporary(Rules::default()).unwrap()).unwrap()).await
}

async fn send(who: &Client, method: Method, url: String, body: Value) -> u16 {
    who.request(method, url).json(&body).send().await.unwrap().status().as_u16()
}

async fn get(who: &Client, url: String) -> Value {
    who.get(url).send().await.unwrap().json().await.unwrap()
}

/// Every address of the API with its method, with something in place of names.
fn addresses() -> Vec<(Method, String)> {
    let api: Value = serde_json::from_str(&description()).unwrap();
    let mut all = vec![(Method::GET, "/api/stream/1/film.m3u8".to_owned())];
    for (path, methods) in api["paths"].as_object().unwrap() {
        let path = path.replace("{id}", "1").replace("{name}", "x").replace("{secret}", "x");
        all.extend(methods.as_object().unwrap().keys().map(|m| (m.to_uppercase().parse().unwrap(), path.clone())));
    }
    all
}

#[tokio::test]
async fn nothing_is_open_to_strangers() {
    let house = server().await;
    let stranger = Client::new();
    assert_eq!(get(&stranger, format!("{house}/api/door")).await, json!({"state": "new", "account": null}));
    enter(&house, "Ana", SECRET).await;
    assert_eq!(get(&stranger, format!("{house}/api/door")).await, json!({"state": "closed", "account": null}));
    let mut closed = 0;
    for (method, path) in addresses().into_iter().filter(|(_, p)| !p.starts_with("/api/door")) {
        let status = send(&stranger, method.clone(), format!("{house}{path}"), json!({})).await;
        assert_eq!(status, 401, "{method} {path}");
        closed += 1;
    }
    assert!(closed > 30, "{closed}");
}

#[tokio::test]
async fn the_first_account_administers_and_has_one_person() {
    let house = server().await;
    let door = format!("{house}/api/door");
    let new = Client::new();
    assert_eq!(send(&new, Method::POST, door.clone(), json!({"name": "Ana", "password": "short"})).await, 422);
    assert_eq!(send(&new, Method::POST, door.clone(), json!({"name": " ", "password": SECRET})).await, 422);
    let admin = enter(&house, " Élise ", SECRET).await;
    let account = json!({"id": 1, "name": "Élise", "kind": "admin", "may_add_sources": true});
    assert_eq!(get(&admin, door.clone()).await, json!({"state": "open", "account": account}));
    // Later, a name that does not exist makes no account.
    assert_eq!(send(&new, Method::POST, door, json!({"name": "Bo", "password": SECRET})).await, 403);
    // Accents and capitals do not matter.
    enter(&house, "elise", SECRET).await;

    let (_, first) = add_person(&house, &admin, person("Élise")).await;
    assert_eq!(add_person(&house, &admin, person("Bo")).await.0, 409);
    assert_eq!(send(&admin, Method::POST, format!("{house}/api/accounts/1/share"), json!({})).await, 404);
    assert_eq!(send(&admin, Method::DELETE, format!("{house}/api/accounts/1"), json!({})).await, 404);
    let own = format!("{house}/api/profiles/{}", first.unwrap());
    assert_eq!(send(&admin, Method::DELETE, own, json!({})).await, 404);
}

#[tokio::test]
async fn only_shared_accounts_have_several_people() {
    let house = server().await;
    let admin = enter(&house, "Ana", SECRET).await;
    let bo_account = add_account(&house, &admin, "Bo", false).await;
    add_account(&house, &admin, "Parents", true).await;
    let taken = json!({"name": "PARENTS", "password": SECRET, "shared": false});
    assert_eq!(send(&admin, Method::POST, format!("{house}/api/accounts"), taken).await, 409);

    let parents = enter(&house, "Parents", SECRET).await;
    let (_, cy) = add_person(&house, &parents, person("Cy")).await;
    assert_eq!(add_person(&house, &parents, person("Di")).await.0, 200);
    assert_eq!(send(&parents, Method::DELETE, format!("{house}/api/profiles/{}", cy.unwrap()), json!({})).await, 204);

    let bo = enter(&house, "Bo", SECRET).await;
    assert_eq!(add_person(&house, &bo, person("Bo")).await.0, 200);
    assert_eq!(add_person(&house, &bo, person("Eve")).await.0, 409);
    assert_eq!(send(&admin, Method::POST, format!("{house}/api/accounts/{bo_account}/share"), json!({})).await, 204);
    assert_eq!(add_person(&house, &bo, person("Eve")).await.0, 200);

    let accounts = get(&admin, format!("{house}/api/accounts")).await;
    let profiles: Vec<&Value> = accounts.as_array().unwrap().iter().map(|a| &a["profiles"]).collect();
    assert_eq!(profiles, [0, 2, 1]);
    assert!(!accounts.to_string().contains("Eve"), "names stay in their account: {accounts}");
}

#[tokio::test]
async fn accounts_do_not_reach_each_other_or_the_administration() {
    let house = server().await;
    let admin = enter(&house, "Ana", SECRET).await;
    add_account(&house, &admin, "Parents", true).await;
    let parents = enter(&house, "Parents", SECRET).await;
    let ana = add_person(&house, &admin, person("Ana")).await.1.unwrap();
    add_person(&house, &parents, person("Cy")).await;

    for (method, path) in [
        (Method::GET, format!("/api/home?profile={ana}")),
        (Method::GET, format!("/api/title?profile={ana}&id=x")),
        (Method::GET, format!("/api/episodes?profile={ana}&id=x")),
        (Method::GET, format!("/api/channels?profile={ana}&market=fr")),
        (Method::PUT, format!("/api/favourite?profile={ana}&id=x")),
        (Method::DELETE, format!("/api/favourite?profile={ana}&id=x")),
        (Method::DELETE, format!("/api/progress?profile={ana}&id=x")),
        (Method::DELETE, format!("/api/profiles/{ana}")),
    ] {
        let status = send(&parents, method.clone(), format!("{house}{path}"), json!({})).await;
        assert_eq!(status, 404, "{method} {path}");
    }
    let progress =
        json!({"profile": ana, "title": "x", "version": 1, "season": 0, "number": 0, "position": 1, "duration": 9});
    assert_eq!(send(&parents, Method::PUT, format!("{house}/api/progress"), progress).await, 404);
    let play = json!({"profile": ana, "title": "x", "codecs": ["h264"], "player": "1"});
    assert_eq!(send(&parents, Method::POST, format!("{house}/api/play"), play).await, 404);
    let download = json!({"profile": ana, "player": "1", "title": "x", "version": 1});
    assert_eq!(send(&parents, Method::POST, format!("{house}/api/downloads"), download).await, 404);
    let kept = json!({"profile": ana, "player": "1"});
    assert_eq!(send(&parents, Method::POST, format!("{house}/api/downloads/kept"), kept).await, 404);
    assert_eq!(send(&parents, Method::PUT, format!("{house}/api/profiles/{ana}"), person("Not Ana")).await, 404);
    assert_eq!(get(&admin, format!("{house}/api/profiles")).await[0]["name"], "Ana");

    let private = ["/api/metadata", "/api/accounts"];
    let mut closed = 0;
    for (method, path) in addresses().into_iter().filter(|(_, p)| private.iter().any(|a| p.starts_with(a))) {
        assert_eq!(send(&parents, method.clone(), format!("{house}{path}"), json!({})).await, 404, "{method} {path}");
        closed += 1;
    }
    assert_eq!(closed, 9);
    assert_eq!(get(&admin, format!("{house}/api/sources")).await, json!([]));
}

#[tokio::test]
async fn a_code_lets_a_device_in_without_the_password() {
    let house = server().await;
    let admin = enter(&house, "Ana", SECRET).await;
    let account = add_account(&house, &admin, "Parents", true).await;
    // The administrator connects the television of others.
    let television = enter_with_code(&house, &admin, Some(account)).await.unwrap();
    assert_eq!(get(&television, format!("{house}/api/door")).await["account"]["name"], "Parents");
    // Whoever holds it cannot let others in, until they give the password.
    assert_eq!(enter_with_code(&house, &television, None).await.err(), Some(403));
    assert_eq!(
        send(&television, Method::PUT, format!("{house}/api/password"), json!({"password": "changed it"})).await,
        403
    );
    let trust = format!("{house}/api/trust");
    assert_eq!(send(&television, Method::POST, trust.clone(), json!({"password": "wrong password"})).await, 403);
    assert_eq!(send(&television, Method::POST, trust, json!({"password": SECRET})).await, 204);
    let phone = enter_with_code(&house, &television, None).await.unwrap();
    assert_eq!(get(&phone, format!("{house}/api/door")).await["account"]["name"], "Parents");
    // Only the administrator chooses another account.
    assert_eq!(enter_with_code(&house, &television, Some(1)).await.err(), Some(404));
    let unknown = json!({"code": "not a code"});
    assert_eq!(send(&admin, Method::POST, format!("{house}/api/devices"), unknown).await, 404);
}

#[tokio::test]
async fn wrong_passwords_have_to_wait() {
    let house = server().await;
    let admin = enter(&house, "Ana", SECRET).await;
    add_account(&house, &admin, "Bo", false).await;
    let guess = json!({"name": "Bo", "password": "a wrong one"});
    let door = format!("{house}/api/door");
    for _ in 0..5 {
        assert_eq!(send(&Client::new(), Method::POST, door.clone(), guess.clone()).await, 403);
    }
    let right = json!({"name": "Bo", "password": SECRET});
    let answer = Client::new().post(&door).json(&right).send().await.unwrap();
    assert_eq!(answer.status(), 429);
    assert!(answer.headers().contains_key("retry-after"));
    // The others are not kept out.
    enter(&house, "Ana", SECRET).await;
    // The same for a name that does not exist: nobody learns who has an account.
    let guess = json!({"name": "Nobody here", "password": "a wrong one"});
    for expected in [403, 403, 403, 403, 403, 429] {
        assert_eq!(send(&Client::new(), Method::POST, door.clone(), guess.clone()).await, expected);
    }
    let other = json!({"name": "Someone else", "password": "a wrong one"});
    assert_eq!(send(&Client::new(), Method::POST, door, other).await, 403);
}

#[tokio::test]
async fn devices_stay_signed_in_until_sent_away() {
    let store = Catalogue::new(Store::temporary(Rules::default()).unwrap()).unwrap();
    let house = serve(&store).await;
    let admin = enter(&house, "Ana", SECRET).await;
    let account = add_account(&house, &admin, "Parents", true).await;
    let (phone, tablet) = (enter(&house, "Parents", SECRET).await, enter(&house, "Parents", SECRET).await);

    // Also after the server started again.
    let house = serve(&store).await;
    let state = async |who: &Client| get(who, format!("{house}/api/door")).await["state"].clone();
    assert_eq!(state(&phone).await, "open");

    let devices = get(&phone, format!("{house}/api/devices")).await;
    assert_eq!(devices.as_array().unwrap().len(), 2, "not those of other accounts");
    assert_eq!((&devices[0]["here"], &devices[1]["here"]), (&json!(true), &json!(false)));
    let (here, other) =
        (format!("{house}/api/devices/{}", devices[0]["id"]), format!("{house}/api/devices/{}", devices[1]["id"]));
    assert_eq!(send(&phone, Method::DELETE, other.clone(), json!({})).await, 403);
    assert_eq!(send(&phone, Method::POST, format!("{house}/api/trust"), json!({"password": SECRET})).await, 204);
    assert_eq!(send(&admin, Method::POST, format!("{house}/api/trust"), json!({"password": SECRET})).await, 204);
    assert_eq!(send(&admin, Method::DELETE, other.clone(), json!({})).await, 404);
    assert_eq!(send(&phone, Method::DELETE, other, json!({})).await, 204);
    assert_eq!(state(&tablet).await, "closed");
    // Leaving needs no password.
    assert_eq!(send(&phone, Method::DELETE, here, json!({})).await, 204);
    assert_eq!(state(&phone).await, "closed");

    // Another password from the administrator sends every device away.
    let phone = enter(&house, "Parents", SECRET).await;
    let reset = format!("{house}/api/accounts/{account}/password");
    assert_eq!(send(&admin, Method::PUT, reset.clone(), json!({"password": "short"})).await, 422);
    assert_eq!(send(&admin, Method::PUT, reset, json!({"password": "another orchard"})).await, 204);
    assert_eq!(state(&phone).await, "closed");
    let phone = enter(&house, "Parents", "another orchard").await;
    assert_eq!(send(&admin, Method::DELETE, format!("{house}/api/accounts/{account}"), json!({})).await, 204);
    assert_eq!(state(&phone).await, "closed");
}

#[tokio::test]
async fn a_pin_keeps_a_child_out_of_the_other_profiles() {
    let house = server().await;
    let admin = enter(&house, "Ana", SECRET).await;
    let account = add_account(&house, &admin, "Parents", true).await;
    let parent = enter(&house, "Parents", SECRET).await;
    let adult = add_person(&house, &parent, person("Bo")).await.1.unwrap();
    let mut little = person("Zoé");
    little["child"] = json!(true);
    let child = add_person(&house, &parent, little.clone()).await.1.unwrap();

    // Nobody gave the password on this one.
    let tablet = enter_with_code(&house, &admin, Some(account)).await.unwrap();
    let home = async |who: &Client, id: i64| {
        who.get(format!("{house}/api/home?profile={id}")).send().await.unwrap().status().as_u16()
    };
    let profile = |id: i64, what: &str| format!("{house}/api/profiles/{id}{what}");
    let pin = |digits: &str| json!({"pin": digits});
    assert_eq!(home(&tablet, adult).await, 200);
    assert_eq!(send(&tablet, Method::PUT, profile(adult, "/pin"), pin("1234")).await, 403);
    assert_eq!(send(&parent, Method::PUT, profile(adult, "/pin"), pin("12a4")).await, 422);
    assert_eq!(send(&parent, Method::PUT, profile(adult, "/pin"), pin("1234")).await, 204);
    assert_eq!((home(&parent, adult).await, home(&tablet, adult).await, home(&tablet, child).await), (200, 423, 200));
    let list = get(&tablet, format!("{house}/api/profiles")).await;
    assert_eq!((&list[0]["locked"], &list[1]["locked"]), (&json!(true), &json!(false)));
    assert!(!list.to_string().contains("argon2"));

    // Nor by changing profiles.
    little["child"] = json!(false);
    assert_eq!(send(&tablet, Method::PUT, profile(child, ""), little).await, 403);
    assert_eq!(add_person(&house, &tablet, person("Cy")).await.0, 403);
    assert_eq!(send(&tablet, Method::DELETE, profile(adult, "/pin"), json!({})).await, 403);
    assert_eq!(send(&tablet, Method::DELETE, profile(adult, ""), json!({})).await, 403);

    // The PIN is needed again after leaving.
    assert_eq!(send(&tablet, Method::POST, profile(adult, "/open"), pin("0000")).await, 403);
    assert_eq!(send(&tablet, Method::POST, profile(adult, "/open"), pin("1234")).await, 204);
    assert_eq!(home(&tablet, adult).await, 200);
    assert_eq!(send(&tablet, Method::POST, format!("{house}/api/profiles/close"), json!({})).await, 204);
    assert_eq!(home(&tablet, adult).await, 423);
    for _ in 0..5 {
        assert_eq!(send(&tablet, Method::POST, profile(adult, "/open"), pin("0000")).await, 403);
    }
    assert_eq!(send(&tablet, Method::POST, profile(adult, "/open"), pin("1234")).await, 429);
    // Other accounts have nothing to do here.
    assert_eq!(send(&admin, Method::POST, profile(adult, "/open"), pin("1234")).await, 404);
    assert_eq!(send(&admin, Method::PUT, profile(adult, "/pin"), pin("1234")).await, 404);
    // Forgotten.
    assert_eq!(send(&parent, Method::DELETE, profile(adult, "/pin"), json!({})).await, 204);
    assert_eq!(home(&tablet, adult).await, 200);
}

#[tokio::test]
async fn devices_have_a_name_one_recognises() {
    let house = server().await;
    let known = [
        ("Canapp/0.1.0 (Android TV; Living Room TV)", "Canapp, Android TV"),
        ("Canapp/0.1 (Apple TV)", "Canapp, Apple TV"),
        ("Canapp/0.1.0 (Android; Phone 7)", "Canapp, Android"),
        ("Mozilla/5.0 (X11; Linux x86_64; rv:140.0) Gecko/20100101 Firefox/140.0", "Firefox, Linux"),
        ("something else", "?"),
    ];
    for (agent, name) in known {
        let answer = Client::new()
            .post(format!("{house}/api/door"))
            .header("user-agent", agent)
            .json(&json!({"name": "Ana", "password": SECRET}));
        let who = home::device(&answer.send().await.unwrap());
        let devices = get(&who, format!("{house}/api/devices")).await;
        let here = devices.as_array().unwrap().iter().find(|d| d["here"] == true).unwrap();
        assert_eq!(here["name"], name, "{agent}");
    }
}
