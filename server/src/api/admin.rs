//! What only the administrator does: the sources, the metadata service and the
//! accounts.

use super::{Answer, App, Failure, done};
use crate::accounts::auth::Password;
use crate::accounts::{Account, AccountCard, AccountKind, Hashed};
use crate::metadata::{MetadataState, NewMetadata};
use crate::sources::{NewSource, Source};
use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use utoipa::ToSchema;

#[utoipa::path(get, path = "/api/sources", responses((status = 200, body = [Source])))]
pub(super) async fn sources(State(app): State<App>) -> Answer<Vec<Source>> {
    let mut sources = app.store.read().sources()?;
    for s in &mut sources {
        s.refreshing = app.refresher.is_running(&s.name);
    }
    Ok(Json(sources))
}

/// Adds a source or changes its login, and starts reading it.
#[utoipa::path(post, path = "/api/sources", request_body = NewSource, responses((status = 202)))]
pub(super) async fn add_source(State(app): State<App>, Json(s): Json<NewSource>) -> Result<StatusCode, Failure> {
    let name = s.name.trim().to_owned();
    app.store.write(move |store| store.save_source(&s)).await?;
    tokio::spawn(async move { app.refresher.refresh(&name).await });
    Ok(StatusCode::ACCEPTED)
}

#[utoipa::path(post, path = "/api/sources/{name}/refresh", params(("name" = String, Path)), responses((status = 202)))]
pub(super) async fn refresh_source(State(app): State<App>, Path(name): Path<String>) -> StatusCode {
    tokio::spawn(async move { app.refresher.refresh(&name).await });
    StatusCode::ACCEPTED
}

#[utoipa::path(delete, path = "/api/sources/{name}", params(("name" = String, Path)), responses((status = 204)))]
pub(super) async fn remove_source(State(app): State<App>, Path(name): Path<String>) -> Result<StatusCode, Failure> {
    app.store.write(move |store| store.remove_source(&name)).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Whether posters and descriptions come from the metadata service.
#[utoipa::path(get, path = "/api/metadata", responses((status = 200, body = MetadataState)))]
pub(super) async fn metadata(State(app): State<App>) -> Json<MetadataState> {
    Json(app.metadata.state())
}

/// Connects to the metadata service. 422 if it does not accept the token.
#[utoipa::path(put, path = "/api/metadata", request_body = NewMetadata, responses((status = 204), (status = 422)))]
pub(super) async fn connect_metadata(
    State(app): State<App>,
    Json(m): Json<NewMetadata>,
) -> Result<StatusCode, Failure> {
    Ok(match app.metadata.connect(&m).await? {
        true => StatusCode::NO_CONTENT,
        false => StatusCode::UNPROCESSABLE_ENTITY,
    })
}

#[utoipa::path(delete, path = "/api/metadata", responses((status = 204)))]
pub(super) async fn disconnect_metadata(State(app): State<App>) -> Result<StatusCode, Failure> {
    app.metadata.disconnect().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Everyone who can sign in.
#[utoipa::path(get, path = "/api/accounts", responses((status = 200, body = [AccountCard])))]
pub(super) async fn accounts(State(app): State<App>) -> Answer<Vec<AccountCard>> {
    Ok(Json(app.door.accounts()?))
}

#[derive(Deserialize, ToSchema)]
pub(super) struct NewAccount {
    name: String,
    password: String,
    /// For several people, each with their profile.
    shared: bool,
}

#[utoipa::path(post, path = "/api/accounts", request_body = NewAccount, responses(
    (status = 200, body = Account),
    (status = 409, description = "The name is taken, or has no letter"),
    (status = 422, description = "The password is too short")))]
pub(super) async fn add_account(State(app): State<App>, Json(a): Json<NewAccount>) -> Result<Response, Failure> {
    let Some(hash) = Hashed::new(a.password).await? else {
        return Ok(StatusCode::UNPROCESSABLE_ENTITY.into_response());
    };
    let kind = if a.shared { AccountKind::Shared } else { AccountKind::Personal };
    let added = app.door.add_account(a.name, hash, kind).await?;
    Ok(added.map_or_else(|| StatusCode::CONFLICT.into_response(), |a| Json(a).into_response()))
}

/// Removes an account with its profiles. The administrator's stays.
#[utoipa::path(delete, path = "/api/accounts/{id}", params(("id" = i64, Path)), responses((status = 204), (status = 404)))]
pub(super) async fn remove_account(State(app): State<App>, Path(id): Path<i64>) -> Result<StatusCode, Failure> {
    Ok(done(app.door.remove_account(id).await?))
}

/// Gives an account another password, and signs its devices out.
#[utoipa::path(put, path = "/api/accounts/{id}/password", params(("id" = i64, Path)), request_body = Password,
    responses((status = 204), (status = 404), (status = 422)))]
pub(super) async fn reset_account(
    State(app): State<App>,
    Path(id): Path<i64>,
    Json(p): Json<Password>,
) -> Result<StatusCode, Failure> {
    let Some(hash) = Hashed::new(p.password).await? else { return Ok(StatusCode::UNPROCESSABLE_ENTITY) };
    Ok(done(app.door.reset_account(id, hash).await?))
}

/// Lets several people use the account of one person.
#[utoipa::path(post, path = "/api/accounts/{id}/share", params(("id" = i64, Path)), responses((status = 204), (status = 404)))]
pub(super) async fn share_account(State(app): State<App>, Path(id): Path<i64>) -> Result<StatusCode, Failure> {
    Ok(done(app.door.share_account(id).await?))
}
