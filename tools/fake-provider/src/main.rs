//! Runs a pretend source by hand, to try the apps without a subscription:
//! user "someone", password "not-a-secret". To see what a failure looks like, a
//! POST to /fail/live/2/gone makes the second channel fail. A stream can be
//! "gone", "silent" or, for a film, "half".

use axum::extract::Path;
use axum::http::StatusCode;
use fake_provider::{Connections, Fault, Provider, film, first, router};

#[tokio::main]
async fn main() {
    let folder = std::env::temp_dir().join("canapp-fake-provider");
    std::fs::create_dir_all(&folder).expect("a temporary folder");
    let connections = Connections::allowing(1);
    let provider = Provider { film: Some(film(&folder)), connections: connections.clone(), ..first() };
    let fail = async move |Path((kind, id, fault)): Path<(String, String, String)>| {
        let fault = match fault.as_str() {
            "gone" => Fault::Gone,
            "silent" => Fault::Silent,
            "half" => Fault::Half,
            _ => return StatusCode::NOT_FOUND,
        };
        connections.fail(&format!("{kind}/{id}"), fault);
        StatusCode::NO_CONTENT
    };
    let router = router(provider).route("/fail/{kind}/{id}/{fault}", axum::routing::post(fail));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:8200").await.expect("port 8200 is free");
    println!("a source allowing one stream on http://127.0.0.1:8200");
    axum::serve(listener, router).await.expect("the server runs");
}
