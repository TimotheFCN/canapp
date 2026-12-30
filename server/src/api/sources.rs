//! The sources that an account takes care of: those for several accounts for the
//! administrator, their own for the others. Nobody hears of those of another.

use super::{Answer, App, Failure, done};
use crate::accounts::AccountKind;
use crate::accounts::auth::Visitor;
use crate::sources::{NewSource, Saved, Source};
use axum::Json;
use axum::extract::{Extension, Path, State};
use axum::http::StatusCode;

/// Nothing for the administrator, whose sources belong to nobody.
fn owner(visitor: &Visitor) -> Option<i64> {
    (visitor.account.kind != AccountKind::Admin).then_some(visitor.account.id)
}

#[utoipa::path(get, path = "/api/sources", responses((status = 200, body = [Source])))]
pub(super) async fn sources(State(app): State<App>, Extension(visitor): Extension<Visitor>) -> Answer<Vec<Source>> {
    let mut sources = app.store.read().sources(owner(&visitor))?;
    for s in &mut sources {
        s.refreshing = app.refresher.is_running(s.id);
    }
    Ok(Json(sources))
}

async fn save(app: App, visitor: Visitor, id: Option<i64>, new: NewSource) -> Result<StatusCode, Failure> {
    let owner = owner(&visitor);
    if owner.is_some() && !visitor.account.may_add_sources {
        return Ok(StatusCode::NOT_FOUND);
    }
    let login = new.login();
    let given = [&new.url, &new.username, &new.password].iter().any(|part| !part.is_empty());
    let complete = login.is_some() || (id.is_some() && !given);
    let accepted = login.as_ref().is_none_or(|login| app.store.read().accepts(owner, login));
    if new.name.trim().is_empty() || !complete || !accepted {
        return Ok(StatusCode::UNPROCESSABLE_ENTITY);
    }
    Ok(match app.store.write(move |store| store.save_source(owner, id, &new)).await? {
        Saved::Done(id) => {
            if login.is_some() {
                tokio::spawn(async move { app.refresher.refresh(id).await });
            }
            StatusCode::ACCEPTED
        }
        Saved::NameTaken => StatusCode::CONFLICT,
        Saved::Unknown => StatusCode::NOT_FOUND,
    })
}

/// Adds a source, and starts reading it.
#[utoipa::path(post, path = "/api/sources", request_body = NewSource, responses(
    (status = 202), (status = 403), (status = 404, description = "This account may not add any"),
    (status = 409, description = "Another one has this name"),
    (status = 422, description = "No name, no login, or an address that is not allowed")))]
pub(super) async fn add_source(
    State(app): State<App>,
    Extension(visitor): Extension<Visitor>,
    Json(new): Json<NewSource>,
) -> Result<StatusCode, Failure> {
    save(app, visitor, None, new).await
}

/// Changes a source. With another login, it is read again.
#[utoipa::path(put, path = "/api/sources/{id}", params(("id" = i64, Path)), request_body = NewSource, responses(
    (status = 202), (status = 403), (status = 404), (status = 409, description = "Another one has this name"),
    (status = 422, description = "No name, a part of a login, or an address that is not allowed")))]
pub(super) async fn change_source(
    State(app): State<App>,
    Extension(visitor): Extension<Visitor>,
    Path(id): Path<i64>,
    Json(new): Json<NewSource>,
) -> Result<StatusCode, Failure> {
    save(app, visitor, Some(id), new).await
}

#[utoipa::path(post, path = "/api/sources/{id}/refresh", params(("id" = i64, Path)), responses((status = 202), (status = 404)))]
pub(super) async fn refresh_source(
    State(app): State<App>,
    Extension(visitor): Extension<Visitor>,
    Path(id): Path<i64>,
) -> Result<StatusCode, Failure> {
    if !app.store.read().has_source(owner(&visitor), id)? {
        return Ok(StatusCode::NOT_FOUND);
    }
    tokio::spawn(async move { app.refresher.refresh(id).await });
    Ok(StatusCode::ACCEPTED)
}

#[utoipa::path(delete, path = "/api/sources/{id}", params(("id" = i64, Path)), responses((status = 204), (status = 403), (status = 404)))]
pub(super) async fn remove_source(
    State(app): State<App>,
    Extension(visitor): Extension<Visitor>,
    Path(id): Path<i64>,
) -> Result<StatusCode, Failure> {
    let owner = owner(&visitor);
    Ok(done(app.store.write(move |store| store.remove_source(owner, id)).await?))
}
