//! Signing devices in, by password or by a code shown on a screen, and managing
//! them.

use super::{App, Failure, done};
use crate::accounts::auth::{Code, Device, DoorView, Entrance, Password, Refused, SignIn, TypedCode, Visitor};
use crate::accounts::{AccountKind, Hashed};
use axum::Json;
use axum::extract::{Extension, Path, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};

impl IntoResponse for Refused {
    fn into_response(self) -> Response {
        match self {
            Refused::WrongPassword => StatusCode::FORBIDDEN.into_response(),
            Refused::TooManyTries(seconds) => {
                (StatusCode::TOO_MANY_REQUESTS, [(header::RETRY_AFTER, HeaderValue::from(seconds))]).into_response()
            }
        }
    }
}

/// Whether this device is signed in, and to which account.
#[utoipa::path(get, path = "/api/door", responses((status = 200, body = DoorView)))]
pub(super) async fn door(State(app): State<App>, headers: HeaderMap) -> Json<DoorView> {
    Json(app.door.look(&headers))
}

/// Signs this device in. On a new server, this makes the account that
/// administers it.
#[utoipa::path(post, path = "/api/door", request_body = SignIn, responses(
    (status = 204),
    (status = 403, description = "Wrong name or password"),
    (status = 422, description = "New account without a name, or with a password that is too short"),
    (status = 429, description = "Too many wrong passwords: wait")))]
pub(super) async fn enter(
    State(app): State<App>,
    headers: HeaderMap,
    Json(who): Json<SignIn>,
) -> Result<Response, Failure> {
    Ok(match app.door.enter(who, &headers).await? {
        Entrance::Open(cookie) => (StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie)]).into_response(),
        Entrance::Refused(refused) => refused.into_response(),
        Entrance::NotEnough => StatusCode::UNPROCESSABLE_ENTITY.into_response(),
    })
}

/// Gives the password again, which allows changes for a while.
#[utoipa::path(post, path = "/api/trust", request_body = Password, responses(
    (status = 204), (status = 403, description = "Wrong password"),
    (status = 429, description = "Too many wrong passwords: wait")))]
pub(super) async fn trust(
    State(app): State<App>,
    Extension(visitor): Extension<Visitor>,
    Json(p): Json<Password>,
) -> Result<Response, Failure> {
    let refused = app.door.trust(&visitor, p.password).await?;
    Ok(refused.map_or_else(|| StatusCode::NO_CONTENT.into_response(), IntoResponse::into_response))
}

/// A code to show, for a device without the password.
#[utoipa::path(post, path = "/api/door/code", responses((status = 200, body = Code)))]
pub(super) async fn ask_code(State(app): State<App>, headers: HeaderMap) -> Json<Code> {
    Json(app.door.ask(&headers))
}

/// Signs this device in if its code was approved.
#[utoipa::path(post, path = "/api/door/code/{secret}", params(("secret" = String, Path)), responses(
    (status = 204, description = "Signed in"),
    (status = 202, description = "Not approved yet"),
    (status = 404, description = "The code is too old")))]
pub(super) async fn collect_code(
    State(app): State<App>,
    headers: HeaderMap,
    Path(secret): Path<String>,
) -> Result<Response, Failure> {
    Ok(match app.door.collect(&secret, &headers).await? {
        Some(Some(cookie)) => (StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie)]).into_response(),
        Some(None) => StatusCode::ACCEPTED.into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    })
}

/// The devices signed in to this account, this one first.
#[utoipa::path(get, path = "/api/devices", responses((status = 200, body = [Device])))]
pub(super) async fn devices(State(app): State<App>, Extension(visitor): Extension<Visitor>) -> Json<Vec<Device>> {
    Json(app.door.devices(&visitor))
}

/// Lets the device that shows this code in, and answers with its name.
#[utoipa::path(post, path = "/api/devices", request_body = TypedCode, responses(
    (status = 200, body = String), (status = 404, description = "No device shows this code")))]
pub(super) async fn approve(
    State(app): State<App>,
    Extension(visitor): Extension<Visitor>,
    Json(typed): Json<TypedCode>,
) -> Response {
    let own = visitor.account.id;
    let account = typed.account.unwrap_or(own);
    if account != own && visitor.account.kind != AccountKind::Admin {
        return StatusCode::NOT_FOUND.into_response();
    }
    match app.door.approve(&typed.code, account) {
        Some(name) => Json(name).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

/// Signs a device of this account out. The one in hand needs no password.
#[utoipa::path(delete, path = "/api/devices/{id}", params(("id" = i64, Path)), responses(
    (status = 204), (status = 403), (status = 404)))]
pub(super) async fn dismiss(
    State(app): State<App>,
    Extension(visitor): Extension<Visitor>,
    Path(id): Path<i64>,
) -> Result<StatusCode, Failure> {
    if id != visitor.device && !visitor.trusted {
        return Ok(StatusCode::FORBIDDEN);
    }
    Ok(done(app.door.dismiss(visitor.account.id, id).await?))
}

/// Changes the password of this account. 422 if it is too short.
#[utoipa::path(put, path = "/api/password", request_body = Password, responses((status = 204), (status = 422)))]
pub(super) async fn change_password(
    State(app): State<App>,
    Extension(visitor): Extension<Visitor>,
    Json(p): Json<Password>,
) -> Result<StatusCode, Failure> {
    let Some(hash) = Hashed::new(p.password).await? else { return Ok(StatusCode::UNPROCESSABLE_ENTITY) };
    Ok(done(app.store.write(move |store| store.set_password(visitor.account.id, &hash)).await?))
}
