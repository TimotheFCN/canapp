//! Starting and stopping a stream, and serving its files.

use super::{App, Failure, Mine, Personal, personal};
use crate::playback::{self, Playing, Refusal};
use axum::Json;
use axum::extract::{Path, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};

personal!(Json<playback::Request>);

/// Starts playing. The answer comes when there is a picture.
#[utoipa::path(post, path = "/api/play", request_body = playback::Request,
    responses((status = 200, body = Playing), (status = 409, body = Refusal)))]
pub(super) async fn play(
    State(app): State<App>,
    Mine(view, Json(request)): Mine<Json<playback::Request>>,
) -> Result<Response, Failure> {
    // In its own task, so that a person who leaves early does not leave a
    // stream half started.
    let playing = tokio::spawn(async move {
        // The language it was made in decides which sound is the original one.
        app.metadata.ask_about(&request.title).await;
        app.players.play(view.viewer, request, &app.refresher).await
    });
    let playing = playing.await??;
    Ok(match playing {
        Ok(playing) => Json(playing).into_response(),
        Err(refusal) => (StatusCode::CONFLICT, Json(refusal)).into_response(),
    })
}

/// Stops playing. A POST, which browsers can still send while closing.
#[utoipa::path(post, path = "/api/stop/{id}", params(("id" = String, Path)), responses((status = 204)))]
pub(super) async fn stop(State(app): State<App>, Path(id): Path<String>) -> StatusCode {
    app.players.stop(&id).await;
    StatusCode::NO_CONTENT
}

/// The files of a stream. Not found means that it ended: play again.
pub(super) async fn part(State(app): State<App>, Path((id, name)): Path<(String, String)>) -> Response {
    let Some(content) = app.players.part(&id, &name).await else { return StatusCode::NOT_FOUND.into_response() };
    let (kind, keep) = match name.rsplit('.').next() {
        Some("m3u8") => ("application/vnd.apple.mpegurl", "no-store"),
        Some("vtt") => ("text/vtt", "no-store"),
        _ => ("video/mp4", "private, max-age=3600"),
    };
    ([(header::CONTENT_TYPE, kind), (header::CACHE_CONTROL, keep)], content).into_response()
}
