//! The HTTP API used by the apps, and the web app itself. What every route
//! shares is here; the routes are in the modules below, by what they are for.

use crate::accounts::AccountKind;
use crate::accounts::auth::{Door, Visitor};
use crate::catalogue::Shared;
use crate::catalogue::entry::Kind;
use crate::downloads::copies::Copies;
use crate::metadata::Metadata;
use crate::playback::Players;
use crate::sources::reach::Clients;
use crate::sources::refresh::Refresher;
use crate::store::{Sort, Store, Viewer};
use axum::Json;
use axum::extract::{Extension, FromRequest, Query, Request, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::{Next, from_fn, from_fn_with_state};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use std::sync::{Arc, MutexGuard};
use std::time::Duration;
use tower_http::compression::CompressionLayer;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::set_header::SetResponseHeaderLayer;
use utoipa::IntoParams;
use utoipa_axum::{router::OpenApiRouter, routes};

mod admin;
mod browse;
mod downloads;
mod playback;
mod profiles;
mod sign_in;
mod sources;

#[derive(Clone)]
pub struct App {
    store: Shared,
    refresher: Refresher,
    metadata: Metadata,
    players: Arc<Players>,
    copies: Arc<Copies>,
    pictures: Clients,
    door: Arc<Door>,
}

impl App {
    /// `metadata` is the address of the metadata service.
    pub async fn new(store: Shared, metadata: &str) -> anyhow::Result<App> {
        let metadata = Metadata::new(store.clone(), metadata)?;
        let players = Players::new(store.clone()).await?;
        Ok(App {
            refresher: Refresher::new(store.clone(), metadata.clone()),
            metadata,
            copies: Copies::new(store.clone(), players.clone())?,
            players,
            // Pictures do not compress, and their size must be known.
            pictures: Clients::new(|client| client.no_gzip().timeout(Duration::from_secs(10)))?,
            door: Arc::new(Door::new(store.clone())?),
            store,
        })
    }

    /// A child must not make their own profile an adult's.
    fn may_change_profiles(&self, visitor: &Visitor) -> anyhow::Result<bool> {
        Ok(visitor.trusted || !self.store.read().is_guarded(visitor.account.id)?)
    }

    pub fn refresher(&self) -> Refresher {
        self.refresher.clone()
    }

    pub fn metadata(&self) -> Metadata {
        self.metadata.clone()
    }
}

/// The catalogue as the person who asks may see it.
struct View {
    store: Shared,
    viewer: Viewer,
}

impl View {
    fn read(&self) -> MutexGuard<'_, Store> {
        self.store.seen_by(self.viewer)
    }
}

struct Failure(anyhow::Error);

impl<E: Into<anyhow::Error>> From<E> for Failure {
    fn from(e: E) -> Self {
        Failure(e.into())
    }
}

impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        eprintln!("request failed: {:#}", self.0);
        StatusCode::INTERNAL_SERVER_ERROR.into_response()
    }
}

type Answer<T> = Result<Json<T>, Failure>;

/// What a request says and what its person may see, once it is certain that the
/// profile it names belongs to the account that sent it.
struct Mine<T>(View, T);

trait Personal {
    fn profile(&self) -> i64;
}

/// For requests that name the profile they are for.
macro_rules! personal {
    ($($request:ty),*) => { $(impl Personal for $request { fn profile(&self) -> i64 { self.0.profile } })* };
}
use personal;

personal!(Query<ProfileQuery>, Query<TitleQuery>);

impl<M, T: FromRequest<App, M> + Personal> FromRequest<App, M> for Mine<T> {
    type Rejection = Response;

    async fn from_request(request: Request, app: &App) -> Result<Self, Response> {
        let visitor = request.extensions().get::<Visitor>().cloned();
        let visitor = visitor.ok_or_else(|| StatusCode::UNAUTHORIZED.into_response())?;
        let asked = T::from_request(request, app).await.map_err(IntoResponse::into_response)?;
        let viewer = app.store.read().viewer(visitor.account.id, asked.profile());
        match viewer.map_err(|e| Failure(e).into_response())? {
            Some((_, true)) if visitor.opened != Some(asked.profile()) => Err(StatusCode::LOCKED.into_response()),
            Some((viewer, _)) => Ok(Mine(View { store: app.store.clone(), viewer }, asked)),
            None => Err(StatusCode::NOT_FOUND.into_response()),
        }
    }
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct ProfileQuery {
    profile: i64,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct TitleQuery {
    profile: i64,
    /// `Title::id`.
    id: String,
}

/// 204, or 404 if there was nothing to change.
fn done(found: bool) -> StatusCode {
    if found { StatusCode::NO_CONTENT } else { StatusCode::NOT_FOUND }
}

/// Lets only signed-in devices through, and says who it is.
async fn members(State(app): State<App>, mut request: Request, next: Next) -> Response {
    let Some(visitor) = app.door.visitor(request.headers()) else { return StatusCode::UNAUTHORIZED.into_response() };
    request.extensions_mut().insert(visitor);
    next.run(request).await
}

/// Behind `members`: only where the password was given lately.
async fn trusted(Extension(visitor): Extension<Visitor>, request: Request, next: Next) -> Response {
    if visitor.trusted { next.run(request).await } else { StatusCode::FORBIDDEN.into_response() }
}

/// Behind `members`: for others, these addresses do not exist.
async fn administrator(Extension(visitor): Extension<Visitor>, request: Request, next: Next) -> Response {
    let admin = visitor.account.kind == AccountKind::Admin;
    if admin { next.run(request).await } else { StatusCode::NOT_FOUND.into_response() }
}

/// Types only used in addresses are not found by themselves.
#[derive(utoipa::OpenApi)]
#[openapi(info(title = "Canapp"), components(schemas(Kind, Sort)))]
struct Description;

/// For everyone who reaches the server.
fn outside() -> OpenApiRouter<App> {
    OpenApiRouter::with_openapi(<Description as utoipa::OpenApi>::openapi())
        .routes(routes!(sign_in::door, sign_in::enter))
        .routes(routes!(sign_in::ask_code))
        .routes(routes!(sign_in::collect_code))
}

/// For signed-in devices.
fn inside() -> OpenApiRouter<App> {
    OpenApiRouter::new()
        .routes(routes!(browse::home))
        .routes(routes!(browse::search))
        .routes(routes!(browse::search_programmes))
        .routes(routes!(browse::genres))
        .routes(routes!(browse::platforms, browse::order_platforms))
        .routes(routes!(browse::markets))
        .routes(routes!(browse::title))
        .routes(routes!(browse::similar))
        .routes(routes!(browse::episodes))
        .routes(routes!(browse::picture))
        .routes(routes!(browse::channels))
        .routes(routes!(browse::evening))
        .routes(routes!(browse::schedule))
        .routes(routes!(profiles::profiles, profiles::add_profile))
        .routes(routes!(profiles::change_profile, profiles::remove_profile))
        .routes(routes!(profiles::open_profile))
        .routes(routes!(profiles::close_profile))
        .routes(routes!(profiles::keep, profiles::unkeep))
        .routes(routes!(profiles::progress, profiles::forget))
        .routes(routes!(playback::play))
        .routes(routes!(playback::stop))
        .routes(routes!(downloads::download))
        .routes(routes!(downloads::kept))
        .routes(routes!(downloads::remove_download))
        .routes(routes!(sign_in::trust))
        .routes(routes!(sign_in::devices))
        .routes(routes!(sign_in::dismiss))
        .routes(routes!(sources::sources))
        .routes(routes!(sources::refresh_source))
        .merge(
            OpenApiRouter::new()
                .routes(routes!(sign_in::approve))
                .routes(routes!(sign_in::change_password))
                .routes(routes!(profiles::set_pin, profiles::remove_pin))
                .routes(routes!(sources::add_source))
                .routes(routes!(sources::change_source, sources::remove_source))
                .route_layer(from_fn(trusted)),
        )
        .merge(administration().route_layer(from_fn(administrator)))
}

/// Only for the administrator.
fn administration() -> OpenApiRouter<App> {
    let changes = OpenApiRouter::new()
        .routes(routes!(admin::connect_metadata, admin::disconnect_metadata))
        .routes(routes!(admin::add_account))
        .routes(routes!(admin::remove_account))
        .routes(routes!(admin::reset_account))
        .routes(routes!(admin::share_account))
        .routes(routes!(admin::set_rights));
    OpenApiRouter::new()
        .routes(routes!(admin::metadata))
        .routes(routes!(admin::accounts))
        .merge(changes.route_layer(from_fn(trusted)))
}

/// The description the apps' clients are generated from.
pub fn description() -> String {
    outside().merge(inside()).to_openapi().to_pretty_json().expect("the description can be written") + "\n"
}

/// `pages` is the folder of the built web app.
pub fn router(app: App, pages: Option<&std::path::Path>) -> axum::Router {
    let signed_in = from_fn_with_state(app.clone(), members);
    let (router, _) = outside().merge(inside().route_layer(signed_in.clone())).split_for_parts();
    let router = router.route("/api/{*rest}", axum::routing::any(|| async { StatusCode::NOT_FOUND }));
    // Pictures do not compress, so the streams stay outside this layer.
    let router = router.layer(CompressionLayer::new());
    let files = axum::Router::new()
        .route("/api/stream/{id}/{name}", axum::routing::get(playback::part))
        .route("/api/downloads/{id}/film.mp4", axum::routing::get(downloads::film))
        .route("/api/downloads/{id}/playing.json", axum::routing::get(downloads::playing))
        .route_layer(signed_in);
    let router = router.merge(files).with_state(app);
    match pages {
        None => router,
        Some(pages) => {
            let forever = HeaderValue::from_static("public, max-age=31536000, immutable");
            let assets = tower::ServiceBuilder::new()
                .layer(SetResponseHeaderLayer::overriding(header::CACHE_CONTROL, forever))
                .layer(CompressionLayer::new())
                .service(ServeDir::new(pages.join("assets")));
            // Any other address is a screen of the app.
            router
                .nest_service("/assets", assets)
                .fallback_service(ServeDir::new(pages).fallback(ServeFile::new(pages.join("index.html"))))
        }
    }
}
