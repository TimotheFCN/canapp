//! The people of an account: their profiles and PINs, what they keep and how far
//! they got.

use super::{Answer, App, Failure, Mine, Personal, TitleQuery, done, personal};
use crate::accounts::Hashed;
use crate::accounts::auth::Visitor;
use crate::accounts::profiles::{NewProfile, Profile, Watch};
use axum::Json;
use axum::extract::{Extension, Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use utoipa::ToSchema;

personal!(Json<Progress>);

/// The people of this account.
#[utoipa::path(get, path = "/api/profiles", responses((status = 200, body = [Profile])))]
pub(super) async fn profiles(State(app): State<App>, Extension(visitor): Extension<Visitor>) -> Answer<Vec<Profile>> {
    let mut profiles = app.store.read().profiles(visitor.account.id)?;
    for p in &mut profiles {
        p.locked &= visitor.opened != Some(p.id);
    }
    Ok(Json(profiles))
}

#[utoipa::path(post, path = "/api/profiles", request_body = NewProfile, responses(
    (status = 200, body = Profile), (status = 409, description = "The account is for one person")))]
pub(super) async fn add_profile(
    State(app): State<App>,
    Extension(visitor): Extension<Visitor>,
    Json(p): Json<NewProfile>,
) -> Result<Response, Failure> {
    if !app.may_change_profiles(&visitor)? {
        return Ok(StatusCode::FORBIDDEN.into_response());
    }
    let added = app.store.write(move |store| store.add_profile(visitor.account.id, &p)).await?;
    app.metadata.wake();
    Ok(added.map_or_else(|| StatusCode::CONFLICT.into_response(), |p| Json(p).into_response()))
}

#[utoipa::path(put, path = "/api/profiles/{id}", params(("id" = i64, Path)), request_body = NewProfile, responses(
    (status = 200, body = Profile), (status = 404)))]
pub(super) async fn change_profile(
    State(app): State<App>,
    Extension(visitor): Extension<Visitor>,
    Path(id): Path<i64>,
    Json(p): Json<NewProfile>,
) -> Result<Response, Failure> {
    if !app.may_change_profiles(&visitor)? {
        return Ok(StatusCode::FORBIDDEN.into_response());
    }
    let changed = app.store.write(move |store| store.change_profile(visitor.account.id, id, &p)).await?;
    // Perhaps another country, with other platforms.
    app.metadata.wake();
    Ok(changed.map_or_else(|| StatusCode::NOT_FOUND.into_response(), |p| Json(p).into_response()))
}

/// Removes a person from a shared account.
#[utoipa::path(delete, path = "/api/profiles/{id}", params(("id" = i64, Path)), responses((status = 204), (status = 404)))]
pub(super) async fn remove_profile(
    State(app): State<App>,
    Extension(visitor): Extension<Visitor>,
    Path(id): Path<i64>,
) -> Result<StatusCode, Failure> {
    if !app.may_change_profiles(&visitor)? {
        return Ok(StatusCode::FORBIDDEN);
    }
    Ok(done(app.store.write(move |store| store.remove_profile(visitor.account.id, id)).await?))
}

#[derive(Deserialize, ToSchema)]
pub(super) struct Pin {
    pin: String,
}

/// Enters a profile that has a PIN, on this device.
#[utoipa::path(post, path = "/api/profiles/{id}/open", params(("id" = i64, Path)), request_body = Pin, responses(
    (status = 204), (status = 403, description = "Not the PIN"),
    (status = 429, description = "Too many tries: see Retry-After")))]
pub(super) async fn open_profile(
    State(app): State<App>,
    Extension(visitor): Extension<Visitor>,
    Path(id): Path<i64>,
    Json(p): Json<Pin>,
) -> Result<Response, Failure> {
    if app.store.read().viewer(visitor.account.id, id)?.is_none() {
        return Ok(StatusCode::NOT_FOUND.into_response());
    }
    let refused = app.door.open(&visitor, id, p.pin).await?;
    Ok(refused.map_or_else(|| StatusCode::NO_CONTENT.into_response(), IntoResponse::into_response))
}

/// Leaves the profile: its PIN will be needed again.
#[utoipa::path(post, path = "/api/profiles/close", responses((status = 204)))]
pub(super) async fn close_profile(State(app): State<App>, Extension(visitor): Extension<Visitor>) -> StatusCode {
    app.door.close(&visitor);
    StatusCode::NO_CONTENT
}

/// Gives a profile a PIN of four digits. Needs the password of the account.
#[utoipa::path(put, path = "/api/profiles/{id}/pin", params(("id" = i64, Path)), request_body = Pin, responses(
    (status = 204), (status = 403), (status = 404), (status = 422, description = "Not four digits")))]
pub(super) async fn set_pin(
    State(app): State<App>,
    Extension(visitor): Extension<Visitor>,
    Path(id): Path<i64>,
    Json(p): Json<Pin>,
) -> Result<StatusCode, Failure> {
    let Some(pin) = Hashed::pin(p.pin).await? else { return Ok(StatusCode::UNPROCESSABLE_ENTITY) };
    let account = visitor.account.id;
    let set = app.store.write(move |store| store.set_pin(account, id, Some(&pin))).await?;
    if set {
        app.door.set_opened(&visitor, Some(id));
    }
    Ok(done(set))
}

/// Also the way out for someone who forgot it.
#[utoipa::path(delete, path = "/api/profiles/{id}/pin", params(("id" = i64, Path)), responses(
    (status = 204), (status = 403), (status = 404)))]
pub(super) async fn remove_pin(
    State(app): State<App>,
    Extension(visitor): Extension<Visitor>,
    Path(id): Path<i64>,
) -> Result<StatusCode, Failure> {
    Ok(done(app.store.write(move |store| store.set_pin(visitor.account.id, id, None)).await?))
}

/// What someone starts or keeps says what else they may like.
fn learn_from(app: App, title_id: String) {
    tokio::spawn(async move { app.metadata.ask_what_is_like(&title_id).await });
}

/// Keeps a title for later, or a channel at the front.
#[utoipa::path(put, path = "/api/favourite", params(TitleQuery), responses((status = 204)))]
pub(super) async fn keep(
    State(app): State<App>,
    Mine(_, Query(q)): Mine<Query<TitleQuery>>,
) -> Result<StatusCode, Failure> {
    let id = q.id.clone();
    app.store.write(move |store| store.set_favourite(q.profile, &q.id, true)).await?;
    learn_from(app, id);
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(delete, path = "/api/favourite", params(TitleQuery), responses((status = 204)))]
pub(super) async fn unkeep(
    State(app): State<App>,
    Mine(_, Query(q)): Mine<Query<TitleQuery>>,
) -> Result<StatusCode, Failure> {
    app.store.write(move |store| store.set_favourite(q.profile, &q.id, false)).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, ToSchema)]
pub(super) struct Progress {
    profile: i64,
    title: String,
    version: i64,
    /// When, in Unix seconds, for what was watched without the server. Now by
    /// default.
    #[serde(default)]
    seen: Option<i64>,
    #[serde(flatten)]
    watch: Watch,
}

/// Remembers how far someone got.
#[utoipa::path(put, path = "/api/progress", request_body = Progress, responses((status = 204)))]
pub(super) async fn progress(
    State(app): State<App>,
    Mine(_, Json(p)): Mine<Json<Progress>>,
) -> Result<StatusCode, Failure> {
    let id = p.title.clone();
    app.store.write(move |store| store.save_watch(p.profile, &p.title, p.version, p.watch, p.seen)).await?;
    learn_from(app, id);
    Ok(StatusCode::NO_CONTENT)
}

/// Removes a title from what to continue.
#[utoipa::path(delete, path = "/api/progress", params(TitleQuery), responses((status = 204)))]
pub(super) async fn forget(
    State(app): State<App>,
    Mine(_, Query(q)): Mine<Query<TitleQuery>>,
) -> Result<StatusCode, Failure> {
    app.store.write(move |store| store.forget_watch(q.profile, &q.id)).await?;
    Ok(StatusCode::NO_CONTENT)
}
