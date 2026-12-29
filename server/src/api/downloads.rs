//! What people keep on their devices.

use super::{Answer, App, Failure, Mine, Personal, done, personal};
use crate::accounts::auth::Visitor;
use crate::downloads::copies::Copies;
use crate::downloads::{Download, DownloadState, NewDownload, OnDevice};
use crate::playback::Playing;
use crate::playback::tracks::Listener;
use crate::store::Store;
use anyhow::Context;
use axum::Json;
use axum::extract::{Extension, Path, Request, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use std::path::PathBuf;
use std::time::Duration;
use tower::ServiceExt;
use tower_http::services::ServeFile;

personal!(Json<NewDownload>, Json<OnDevice>);

fn list(store: &Store, copies: &Copies, profile: i64, player: &str) -> anyhow::Result<Vec<Download>> {
    let downloads = store.downloads(profile, player)?;
    Ok(downloads.into_iter().map(|(download, key)| copies.describe(download, &key)).collect())
}

/// Keeps a film or episodes on a device. The answer has those that a source
/// allows, perhaps none.
#[utoipa::path(post, path = "/api/downloads", request_body = NewDownload, responses((status = 200, body = [Download])))]
pub(super) async fn download(
    State(app): State<App>,
    Mine(view, Json(new)): Mine<Json<NewDownload>>,
) -> Answer<Vec<Download>> {
    // Not everything is for everyone.
    if view.read().title(&new.title)?.is_none() {
        return Ok(Json(Vec::new()));
    }
    if new.season.is_some() {
        app.refresher.ask_about(view.viewer, &new.title)?;
        app.refresher.first_answer(view.viewer, &new.title).await?;
    }
    let (profile, player, viewer) = (new.profile, new.player.clone(), view.viewer);
    let ids = app.store.write(move |store| store.add_downloads(viewer, &new)).await?;
    let store = app.store.read();
    for id in &ids {
        if let Some((_, _, key)) = store.download(viewer.account, id)? {
            app.copies.retry(&key);
        }
    }
    let mut all = list(&store, &app.copies, profile, &player)?;
    all.retain(|download| ids.contains(&download.id));
    Ok(Json(all))
}

/// What a person may still keep on a device, and how far the server is with it.
/// What is not in the answer is to be removed.
#[utoipa::path(post, path = "/api/downloads/kept", request_body = OnDevice, responses((status = 200, body = [Download])))]
pub(super) async fn kept(State(app): State<App>, Mine(_, Json(kept)): Mine<Json<OnDevice>>) -> Answer<Vec<Download>> {
    let (profile, player) = (kept.profile, kept.player.clone());
    app.store.write(move |store| store.hear_from(&kept)).await?;
    Ok(Json(list(&app.store.read(), &app.copies, profile, &player)?))
}

/// A device does not keep it any more.
#[utoipa::path(delete, path = "/api/downloads/{id}", params(("id" = String, Path)), responses(
    (status = 204), (status = 404)))]
pub(super) async fn remove_download(
    State(app): State<App>,
    Extension(visitor): Extension<Visitor>,
    Path(id): Path<String>,
) -> Result<StatusCode, Failure> {
    Ok(done(app.store.write(move |store| store.remove_download(visitor.account.id, &id)).await?))
}

const LOOK_EVERY: Duration = Duration::from_millis(500);

struct Arrived {
    download: Download,
    profile: i64,
    key: String,
    film: PathBuf,
}

/// Waits for the file of a download. A device can then ask for it while its app
/// is there, and get it long after.
async fn arrived(app: &App, visitor: &Visitor, id: &str) -> Result<Result<Arrived, StatusCode>, Failure> {
    loop {
        let found = app.store.read().download(visitor.account.id, id)?;
        let Some((download, profile, key)) = found else { return Ok(Err(StatusCode::NOT_FOUND)) };
        if let Some(film) = app.copies.ready(&key) {
            return Ok(Ok(Arrived { download, profile, key, film }));
        }
        match app.copies.describe(download, &key).state {
            DownloadState::Received => return Ok(Err(StatusCode::GONE)),
            DownloadState::Unavailable => return Ok(Err(StatusCode::BAD_GATEWAY)),
            _ => tokio::time::sleep(LOOK_EVERY).await,
        }
    }
}

/// The film, of which a device can ask for the rest.
pub(super) async fn film(
    State(app): State<App>,
    Extension(visitor): Extension<Visitor>,
    Path(id): Path<String>,
    mut request: Request,
) -> Result<Response, Failure> {
    let film = match arrived(&app, &visitor, &id).await? {
        Ok(arrived) => arrived.film,
        Err(status) => return Ok(status.into_response()),
    };
    let file = std::fs::metadata(&film)?;
    let written = file.modified()?.duration_since(std::time::UNIX_EPOCH)?.as_millis();
    let tag: HeaderValue = format!("\"{:x}-{written:x}\"", file.len()).parse()?;
    // The rest of another file would not go with what the device has.
    if request.headers().get(header::IF_RANGE).is_some_and(|known| *known != tag) {
        request.headers_mut().remove(header::RANGE);
    }
    let mut response = ServeFile::new(film).oneshot(request).await?.into_response();
    response.headers_mut().insert(header::ETAG, tag);
    response.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(response)
}

/// What is in it, said as for a stream.
pub(super) async fn playing(
    State(app): State<App>,
    Extension(visitor): Extension<Visitor>,
    Path(id): Path<String>,
) -> Result<Response, Failure> {
    let Arrived { download, profile, key, .. } = match arrived(&app, &visitor, &id).await? {
        Ok(arrived) => arrived,
        Err(status) => return Ok(status.into_response()),
    };
    let contents = app.copies.contents(&key)?;
    let store = app.store.read();
    let person = store.profile(profile)?.context("no such profile")?.profile;
    let spoken = store.original_language(&download.title)?;
    let listener = Listener {
        language: &person.language,
        market: &person.market,
        original: person.original,
        spoken: spoken.as_deref(),
    };
    let audio_playing = listener.sound(&contents.audio, None);
    let sound = contents.audio.iter().find(|t| Some(t.index) == audio_playing);
    Ok(Json(Playing {
        address: format!("/api/downloads/{id}/film.mp4"),
        id,
        version: download.version,
        at: Some(0.0),
        from: 0.0,
        delay: None,
        duration: contents.duration,
        quality: download.quality,
        qualities: vec![download.quality],
        versions: vec![download.version],
        audio_playing,
        subtitles_suggested: listener.subtitles(&contents.subtitles, sound),
        audio: contents.audio,
        subtitles: contents.subtitles,
        subtitles_in: None,
    })
    .into_response())
}
