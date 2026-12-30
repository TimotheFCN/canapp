//! What only the administrator does: the metadata service, which is one for
//! everyone, and the accounts.

use super::{Answer, App, Failure, done};
use crate::accounts::auth::Password;
use crate::accounts::{Account, AccountCard, AccountKind, Hashed, Rights};
use crate::metadata::{MetadataState, NewMetadata};
use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use utoipa::ToSchema;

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

/// Changes what an account may do.
#[utoipa::path(put, path = "/api/accounts/{id}/rights", params(("id" = i64, Path)), request_body = Rights,
    responses((status = 204), (status = 404)))]
pub(super) async fn set_rights(
    State(app): State<App>,
    Path(id): Path<i64>,
    Json(rights): Json<Rights>,
) -> Result<StatusCode, Failure> {
    Ok(done(app.door.set_rights(id, rights).await?))
}
