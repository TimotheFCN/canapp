//! The HTTP API used by the apps, and the web app itself.

use crate::accounts::{Account, AccountCard, AccountKind, Hashed};
use crate::browse::{Channel, Episodes, Group, Home, Page, Schedule, Showing};
use crate::catalogue::Shared;
use crate::door::{Code, Device, Door, DoorView, Entrance, Password, Refused, SignIn, TypedCode, Visitor};
use crate::entry::{Kind, Programme};
use crate::metadata::{Metadata, MetadataState, NewMetadata};
use crate::people::{NewProfile, Profile, Watch};
use crate::platforms::Platform;
use crate::play::{self, Players, Playing, Refusal};
use crate::refresh::Refresher;
use crate::sources::{NewSource, Source};
use crate::store::{Search, Sort, Store, Title, Viewer};
use axum::Json;
use axum::extract::{Extension, FromRequest, Path, Query, Request, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::middleware::{Next, from_fn, from_fn_with_state};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::{Arc, MutexGuard};
use std::time::Duration;
use tower_http::compression::CompressionLayer;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::set_header::SetResponseHeaderLayer;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};

#[derive(Clone)]
pub struct App {
    store: Shared,
    refresher: Refresher,
    metadata: Metadata,
    players: Arc<Players>,
    pictures: reqwest::Client,
    door: Arc<Door>,
}

impl App {
    /// `metadata` is the address of the metadata service.
    pub async fn new(store: Shared, metadata: &str) -> anyhow::Result<App> {
        let metadata = Metadata::new(store.clone(), metadata)?;
        Ok(App {
            refresher: Refresher::new(store.clone(), metadata.clone()),
            metadata,
            players: Players::new(store.clone()).await?,
            // Pictures do not compress, and their size must be known.
            pictures: reqwest::Client::builder().no_gzip().timeout(Duration::from_secs(10)).build()?,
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

macro_rules! personal {
    ($($request:ty),*) => { $(impl Personal for $request { fn profile(&self) -> i64 { self.0.profile } })* };
}

personal!(
    Query<ProfileQuery>,
    Query<TitleQuery>,
    Query<SearchQuery>,
    Json<PlatformOrder>,
    Query<ProgrammesQuery>,
    Query<KindQuery>,
    Query<PlatformsQuery>,
    Query<ChannelsQuery>,
    Query<EveningQuery>,
    Json<Progress>,
    Json<play::Request>
);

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

/// Everything on the first screen.
#[utoipa::path(get, path = "/api/home", params(ProfileQuery), responses((status = 200, body = Home)))]
async fn home(State(app): State<App>, Mine(view, Query(q)): Mine<Query<ProfileQuery>>) -> Answer<Home> {
    let home = view.read().home(q.profile)?;
    // The series they will most likely open: their new episodes are ready then.
    for r in home.resume.iter().take(READY).filter(|r| r.title.kind == Kind::Series) {
        app.refresher.ask_about(view.viewer, &r.title.id)?;
    }
    Ok(Json(home))
}

const READY: usize = 6;

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct SearchQuery {
    profile: i64,
    /// Words of the name; everything if empty.
    #[serde(default)]
    q: String,
    kind: Option<Kind>,
    genre: Option<String>,
    /// `Platform::id`.
    platform: Option<u32>,
    #[serde(default)]
    sort: Sort,
    /// Only event channels, or only the others.
    event: Option<bool>,
    /// The country whose channels come first.
    home: Option<String>,
    limit: Option<usize>,
    offset: Option<usize>,
}

const MAX_PAGE: usize = 200;

/// Films, series and channels, by name or genre.
#[utoipa::path(get, path = "/api/search", params(SearchQuery), responses((status = 200, body = [Title])))]
async fn search(Mine(view, Query(q)): Mine<Query<SearchQuery>>) -> Answer<Vec<Title>> {
    let store = view.read();
    let region = store.region_of(q.profile)?;
    Ok(Json(store.search(Search {
        text: &q.q,
        kind: q.kind,
        genre: q.genre.as_deref(),
        platform: q.platform,
        region: Some(&region),
        sort: q.sort,
        event: q.event,
        home: q.home.as_deref(),
        limit: q.limit.unwrap_or(60).min(MAX_PAGE),
        offset: q.offset.unwrap_or(0),
    })?))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct ProgrammesQuery {
    profile: i64,
    /// Words of the name.
    q: String,
}

/// Programmes of the channels, by name.
#[utoipa::path(get, path = "/api/search/programmes", params(ProgrammesQuery), responses((status = 200, body = [Showing])))]
async fn search_programmes(Mine(view, Query(q)): Mine<Query<ProgrammesQuery>>) -> Answer<Vec<Showing>> {
    Ok(Json(view.read().search_programmes(q.profile, &q.q)?))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct KindQuery {
    profile: i64,
    kind: Kind,
}

/// The genres of films or series, largest first.
#[utoipa::path(get, path = "/api/genres", params(KindQuery), responses((status = 200, body = [Group])))]
async fn genres(Mine(view, Query(q)): Mine<Query<KindQuery>>) -> Answer<Vec<Group>> {
    Ok(Json(view.read().genres(q.kind)?))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct PlatformsQuery {
    profile: i64,
    /// Only those that offer films, or series.
    kind: Option<Kind>,
}

/// The streaming platforms of this person's country, in their order.
#[utoipa::path(get, path = "/api/platforms", params(PlatformsQuery), responses((status = 200, body = [Platform])))]
async fn platforms(Mine(view, Query(q)): Mine<Query<PlatformsQuery>>) -> Answer<Vec<Platform>> {
    Ok(Json(view.read().platforms(q.profile, q.kind)?))
}

#[derive(Deserialize, ToSchema)]
struct PlatformOrder {
    profile: i64,
    /// Numbers of platforms. Those left out come after.
    order: Vec<u32>,
}

/// Puts the platforms in the order this person likes.
#[utoipa::path(put, path = "/api/platforms", request_body = PlatformOrder, responses((status = 204)))]
async fn order_platforms(
    State(app): State<App>,
    Mine(_, Json(p)): Mine<Json<PlatformOrder>>,
) -> Result<StatusCode, Failure> {
    app.store.write(move |store| store.order_platforms(p.profile, &p.order)).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Every known country, those with the most channels first.
#[utoipa::path(get, path = "/api/markets", responses((status = 200, body = [Group])))]
async fn markets(State(app): State<App>, Extension(visitor): Extension<Visitor>) -> Answer<Vec<Group>> {
    // Asked before there is a profile, which has a country.
    Ok(Json(app.store.seen_by(Viewer { account: visitor.account.id, child: false }).markets()?))
}

/// The page of a film, series or channel.
#[utoipa::path(get, path = "/api/title", params(TitleQuery), responses((status = 200, body = Page), (status = 404)))]
async fn title(State(app): State<App>, Mine(view, Query(q)): Mine<Query<TitleQuery>>) -> Result<Response, Failure> {
    app.metadata.ask_about(&q.id).await;
    app.refresher.ask_about(view.viewer, &q.id)?;
    // Before reading the page, or an answer between the two would be missed.
    let complete = !app.refresher.is_asking(view.viewer, &q.id, true)?;
    let page = view.read().page(q.profile, &q.id)?;
    Ok(match page {
        Some(page) => Json(Page { complete, ..page }).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    })
}

/// Films or series like this one.
#[utoipa::path(get, path = "/api/similar", params(TitleQuery), responses((status = 200, body = [Title])))]
async fn similar(State(app): State<App>, Mine(view, Query(q)): Mine<Query<TitleQuery>>) -> Answer<Vec<Title>> {
    app.metadata.ask_what_is_like(&q.id).await;
    Ok(Json(view.read().similar(&q.id)?))
}

/// The episodes of a series: at first those there should be, then those that the
/// sources have.
#[utoipa::path(get, path = "/api/episodes", params(TitleQuery), responses((status = 200, body = Episodes)))]
async fn episodes(State(app): State<App>, Mine(view, Query(q)): Mine<Query<TitleQuery>>) -> Answer<Episodes> {
    app.refresher.ask_about(view.viewer, &q.id)?;
    let expected = async {
        app.metadata.ask_about_episodes(&q.id).await;
        if view.read().episodes(&q.id, true)?.is_empty() {
            std::future::pending::<()>().await;
        }
        anyhow::Ok(())
    };
    // The metadata service is quicker than most sources.
    tokio::select! {
        biased;
        answered = app.refresher.first_answer(view.viewer, &q.id) => {
            answered?;
            app.metadata.ask_about_episodes(&q.id).await;
        }
        found = expected => found?,
    }
    let complete = !app.refresher.is_asking(view.viewer, &q.id, true)?;
    let episodes = view.read().episodes(&q.id, !complete)?;
    Ok(Json(Episodes { episodes, complete }))
}

/// The picture of a title, fetched for the app. Logos often come from
/// addresses a secure page cannot load.
#[utoipa::path(get, path = "/api/picture", params(TitleQuery), responses((status = 200), (status = 404)))]
async fn picture(State(app): State<App>, Mine(view, Query(q)): Mine<Query<TitleQuery>>) -> Result<Response, Failure> {
    let url = view.read().title(&q.id)?.and_then(|t| t.image).filter(|u| u.starts_with("http"));
    let Some(url) = url else { return Ok(StatusCode::NOT_FOUND.into_response()) };
    let answer = app.pictures.get(url).send().await.and_then(|r| r.error_for_status());
    let Ok(answer) = answer else { return Ok(StatusCode::NOT_FOUND.into_response()) };
    let kind = answer.headers().get(header::CONTENT_TYPE).cloned();
    let Some(kind) = kind.filter(|k| k.to_str().is_ok_and(|k| k.starts_with("image/") && !k.contains("svg"))) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    if answer.content_length().is_none_or(|n| n > MAX_PICTURE) {
        return Ok(StatusCode::NOT_FOUND.into_response());
    }
    let keep = HeaderValue::from_static("private, max-age=604800");
    Ok(([(header::CONTENT_TYPE, kind), (header::CACHE_CONTROL, keep)], answer.bytes().await?).into_response())
}

const MAX_PICTURE: u64 = 4_000_000;

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct ChannelsQuery {
    profile: i64,
    market: String,
    /// Event channels instead of the others.
    #[serde(default)]
    event: bool,
}

/// The channels of a country, with what is on.
#[utoipa::path(get, path = "/api/channels", params(ChannelsQuery), responses((status = 200, body = [Channel])))]
async fn channels(Mine(view, Query(q)): Mine<Query<ChannelsQuery>>) -> Answer<Vec<Channel>> {
    Ok(Json(view.read().channels(q.profile, &q.market, q.event)?))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct EveningQuery {
    profile: i64,
    market: String,
    /// When the evening starts for this person, in Unix seconds.
    from: i64,
}

/// The evening programmes of the channels of a country, by title.
#[utoipa::path(get, path = "/api/evening", params(EveningQuery), responses((status = 200, body = BTreeMap<String, Vec<Programme>>)))]
async fn evening(Mine(view, Query(q)): Mine<Query<EveningQuery>>) -> Answer<BTreeMap<String, Vec<Programme>>> {
    Ok(Json(view.read().evening(&q.market, q.from)?))
}

/// The programmes of a channel, from the first that can be watched again.
#[utoipa::path(get, path = "/api/schedule", params(TitleQuery), responses((status = 200, body = Schedule)))]
async fn schedule(State(app): State<App>, Mine(view, Query(q)): Mine<Query<TitleQuery>>) -> Answer<Schedule> {
    // What is known is better than nothing.
    if let Err(e) = app.refresher.ask_past(view.viewer, &q.id).await {
        eprintln!("asking for the past programmes of {}: {e:#}", q.id);
    }
    Ok(Json(view.read().schedule(&q.id)?))
}

/// 204, or 404 if there was nothing to change.
fn done(found: bool) -> StatusCode {
    if found { StatusCode::NO_CONTENT } else { StatusCode::NOT_FOUND }
}

/// The people of this account.
#[utoipa::path(get, path = "/api/profiles", responses((status = 200, body = [Profile])))]
async fn profiles(State(app): State<App>, Extension(visitor): Extension<Visitor>) -> Answer<Vec<Profile>> {
    let mut profiles = app.store.read().profiles(visitor.account.id)?;
    for p in &mut profiles {
        p.locked &= visitor.opened != Some(p.id);
    }
    Ok(Json(profiles))
}

#[utoipa::path(post, path = "/api/profiles", request_body = NewProfile, responses(
    (status = 200, body = Profile), (status = 409, description = "The account is for one person")))]
async fn add_profile(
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
async fn change_profile(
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
async fn remove_profile(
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
struct Pin {
    pin: String,
}

/// Enters a profile that has a PIN, on this device.
#[utoipa::path(post, path = "/api/profiles/{id}/open", params(("id" = i64, Path)), request_body = Pin, responses(
    (status = 204), (status = 403, description = "Not the PIN"),
    (status = 429, description = "Too many tries: see Retry-After")))]
async fn open_profile(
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
async fn close_profile(State(app): State<App>, Extension(visitor): Extension<Visitor>) -> StatusCode {
    app.door.close(&visitor);
    StatusCode::NO_CONTENT
}

/// Gives a profile a PIN of four digits. Needs the password of the account.
#[utoipa::path(put, path = "/api/profiles/{id}/pin", params(("id" = i64, Path)), request_body = Pin, responses(
    (status = 204), (status = 403), (status = 404), (status = 422, description = "Not four digits")))]
async fn set_pin(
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
async fn remove_pin(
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
async fn keep(State(app): State<App>, Mine(_, Query(q)): Mine<Query<TitleQuery>>) -> Result<StatusCode, Failure> {
    let id = q.id.clone();
    app.store.write(move |store| store.set_favourite(q.profile, &q.id, true)).await?;
    learn_from(app, id);
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(delete, path = "/api/favourite", params(TitleQuery), responses((status = 204)))]
async fn unkeep(State(app): State<App>, Mine(_, Query(q)): Mine<Query<TitleQuery>>) -> Result<StatusCode, Failure> {
    app.store.write(move |store| store.set_favourite(q.profile, &q.id, false)).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, ToSchema)]
struct Progress {
    profile: i64,
    title: String,
    version: i64,
    #[serde(flatten)]
    watch: Watch,
}

/// Remembers how far someone got.
#[utoipa::path(put, path = "/api/progress", request_body = Progress, responses((status = 204)))]
async fn progress(State(app): State<App>, Mine(_, Json(p)): Mine<Json<Progress>>) -> Result<StatusCode, Failure> {
    let id = p.title.clone();
    app.store.write(move |store| store.save_watch(p.profile, &p.title, p.version, p.watch)).await?;
    learn_from(app, id);
    Ok(StatusCode::NO_CONTENT)
}

/// Removes a title from what to continue.
#[utoipa::path(delete, path = "/api/progress", params(TitleQuery), responses((status = 204)))]
async fn forget(State(app): State<App>, Mine(_, Query(q)): Mine<Query<TitleQuery>>) -> Result<StatusCode, Failure> {
    app.store.write(move |store| store.forget_watch(q.profile, &q.id)).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, path = "/api/sources", responses((status = 200, body = [Source])))]
async fn sources(State(app): State<App>) -> Answer<Vec<Source>> {
    let mut sources = app.store.read().sources()?;
    for s in &mut sources {
        s.refreshing = app.refresher.is_running(&s.name);
    }
    Ok(Json(sources))
}

/// Adds a source or changes its login, and starts reading it.
#[utoipa::path(post, path = "/api/sources", request_body = NewSource, responses((status = 202)))]
async fn add_source(State(app): State<App>, Json(s): Json<NewSource>) -> Result<StatusCode, Failure> {
    let name = s.name.trim().to_owned();
    app.store.write(move |store| store.save_source(&s)).await?;
    tokio::spawn(async move { app.refresher.refresh(&name).await });
    Ok(StatusCode::ACCEPTED)
}

#[utoipa::path(post, path = "/api/sources/{name}/refresh", params(("name" = String, Path)), responses((status = 202)))]
async fn refresh_source(State(app): State<App>, Path(name): Path<String>) -> StatusCode {
    tokio::spawn(async move { app.refresher.refresh(&name).await });
    StatusCode::ACCEPTED
}

#[utoipa::path(delete, path = "/api/sources/{name}", params(("name" = String, Path)), responses((status = 204)))]
async fn remove_source(State(app): State<App>, Path(name): Path<String>) -> Result<StatusCode, Failure> {
    app.store.write(move |store| store.remove_source(&name)).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Whether posters and descriptions come from the metadata service.
#[utoipa::path(get, path = "/api/metadata", responses((status = 200, body = MetadataState)))]
async fn metadata(State(app): State<App>) -> Json<MetadataState> {
    Json(app.metadata.state())
}

/// Connects to the metadata service. 422 if it does not accept the token.
#[utoipa::path(put, path = "/api/metadata", request_body = NewMetadata, responses((status = 204), (status = 422)))]
async fn connect_metadata(State(app): State<App>, Json(m): Json<NewMetadata>) -> Result<StatusCode, Failure> {
    Ok(match app.metadata.connect(&m).await? {
        true => StatusCode::NO_CONTENT,
        false => StatusCode::UNPROCESSABLE_ENTITY,
    })
}

#[utoipa::path(delete, path = "/api/metadata", responses((status = 204)))]
async fn disconnect_metadata(State(app): State<App>) -> Result<StatusCode, Failure> {
    app.metadata.disconnect().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Starts playing. The answer comes when there is a picture.
#[utoipa::path(post, path = "/api/play", request_body = play::Request,
    responses((status = 200, body = Playing), (status = 409, body = Refusal)))]
async fn play(
    State(app): State<App>,
    Mine(view, Json(request)): Mine<Json<play::Request>>,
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
async fn stop(State(app): State<App>, Path(id): Path<String>) -> StatusCode {
    app.players.stop(&id).await;
    StatusCode::NO_CONTENT
}

/// The files of a stream. Not found means that it ended: play again.
async fn part(State(app): State<App>, Path((id, name)): Path<(String, String)>) -> Response {
    let Some(content) = app.players.part(&id, &name).await else { return StatusCode::NOT_FOUND.into_response() };
    let (kind, keep) = match name.rsplit('.').next() {
        Some("m3u8") => ("application/vnd.apple.mpegurl", "no-store"),
        Some("vtt") => ("text/vtt", "no-store"),
        _ => ("video/mp4", "private, max-age=3600"),
    };
    ([(header::CONTENT_TYPE, kind), (header::CACHE_CONTROL, keep)], content).into_response()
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
async fn door(State(app): State<App>, headers: HeaderMap) -> Json<DoorView> {
    Json(app.door.look(&headers))
}

/// Signs this device in. On a new server, this makes the account that
/// administers it.
#[utoipa::path(post, path = "/api/door", request_body = SignIn, responses(
    (status = 204),
    (status = 403, description = "Wrong name or password"),
    (status = 422, description = "New account without a name, or with a password that is too short"),
    (status = 429, description = "Too many wrong passwords: wait")))]
async fn enter(State(app): State<App>, headers: HeaderMap, Json(who): Json<SignIn>) -> Result<Response, Failure> {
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
async fn trust(
    State(app): State<App>,
    Extension(visitor): Extension<Visitor>,
    Json(p): Json<Password>,
) -> Result<Response, Failure> {
    let refused = app.door.trust(&visitor, p.password).await?;
    Ok(refused.map_or_else(|| StatusCode::NO_CONTENT.into_response(), IntoResponse::into_response))
}

/// A code to show, for a device without the password.
#[utoipa::path(post, path = "/api/door/code", responses((status = 200, body = Code)))]
async fn ask_code(State(app): State<App>, headers: HeaderMap) -> Json<Code> {
    Json(app.door.ask(&headers))
}

/// Signs this device in if its code was approved.
#[utoipa::path(post, path = "/api/door/code/{secret}", params(("secret" = String, Path)), responses(
    (status = 204, description = "Signed in"),
    (status = 202, description = "Not approved yet"),
    (status = 404, description = "The code is too old")))]
async fn collect_code(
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
async fn devices(State(app): State<App>, Extension(visitor): Extension<Visitor>) -> Json<Vec<Device>> {
    Json(app.door.devices(&visitor))
}

/// Lets the device that shows this code in, and answers with its name.
#[utoipa::path(post, path = "/api/devices", request_body = TypedCode, responses(
    (status = 200, body = String), (status = 404, description = "No device shows this code")))]
async fn approve(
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
async fn dismiss(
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
async fn change_password(
    State(app): State<App>,
    Extension(visitor): Extension<Visitor>,
    Json(p): Json<Password>,
) -> Result<StatusCode, Failure> {
    let Some(hash) = Hashed::new(p.password).await? else { return Ok(StatusCode::UNPROCESSABLE_ENTITY) };
    Ok(done(app.store.write(move |store| store.set_password(visitor.account.id, &hash)).await?))
}

/// Everyone who can sign in.
#[utoipa::path(get, path = "/api/accounts", responses((status = 200, body = [AccountCard])))]
async fn accounts(State(app): State<App>) -> Answer<Vec<AccountCard>> {
    Ok(Json(app.door.accounts()?))
}

#[derive(Deserialize, ToSchema)]
struct NewAccount {
    name: String,
    password: String,
    /// For several people, each with their profile.
    shared: bool,
}

#[utoipa::path(post, path = "/api/accounts", request_body = NewAccount, responses(
    (status = 200, body = Account),
    (status = 409, description = "The name is taken, or has no letter"),
    (status = 422, description = "The password is too short")))]
async fn add_account(State(app): State<App>, Json(a): Json<NewAccount>) -> Result<Response, Failure> {
    let Some(hash) = Hashed::new(a.password).await? else {
        return Ok(StatusCode::UNPROCESSABLE_ENTITY.into_response());
    };
    let kind = if a.shared { AccountKind::Shared } else { AccountKind::Personal };
    let added = app.door.add_account(a.name, hash, kind).await?;
    Ok(added.map_or_else(|| StatusCode::CONFLICT.into_response(), |a| Json(a).into_response()))
}

/// Removes an account with its profiles. The administrator's stays.
#[utoipa::path(delete, path = "/api/accounts/{id}", params(("id" = i64, Path)), responses((status = 204), (status = 404)))]
async fn remove_account(State(app): State<App>, Path(id): Path<i64>) -> Result<StatusCode, Failure> {
    Ok(done(app.door.remove_account(id).await?))
}

/// Gives an account another password, and signs its devices out.
#[utoipa::path(put, path = "/api/accounts/{id}/password", params(("id" = i64, Path)), request_body = Password,
    responses((status = 204), (status = 404), (status = 422)))]
async fn reset_account(
    State(app): State<App>,
    Path(id): Path<i64>,
    Json(p): Json<Password>,
) -> Result<StatusCode, Failure> {
    let Some(hash) = Hashed::new(p.password).await? else { return Ok(StatusCode::UNPROCESSABLE_ENTITY) };
    Ok(done(app.door.reset_account(id, hash).await?))
}

/// Lets several people use the account of one person.
#[utoipa::path(post, path = "/api/accounts/{id}/share", params(("id" = i64, Path)), responses((status = 204), (status = 404)))]
async fn share_account(State(app): State<App>, Path(id): Path<i64>) -> Result<StatusCode, Failure> {
    Ok(done(app.door.share_account(id).await?))
}

/// Types only used in addresses are not found by themselves.
#[derive(utoipa::OpenApi)]
#[openapi(info(title = "Canapp"), components(schemas(Kind, Sort)))]
struct Description;

/// For everyone who reaches the server.
fn outside() -> OpenApiRouter<App> {
    OpenApiRouter::with_openapi(<Description as utoipa::OpenApi>::openapi())
        .routes(routes!(door, enter))
        .routes(routes!(ask_code))
        .routes(routes!(collect_code))
}

/// For signed-in devices.
fn inside() -> OpenApiRouter<App> {
    OpenApiRouter::new()
        .routes(routes!(home))
        .routes(routes!(search))
        .routes(routes!(search_programmes))
        .routes(routes!(genres))
        .routes(routes!(platforms, order_platforms))
        .routes(routes!(markets))
        .routes(routes!(title))
        .routes(routes!(similar))
        .routes(routes!(episodes))
        .routes(routes!(picture))
        .routes(routes!(channels))
        .routes(routes!(evening))
        .routes(routes!(schedule))
        .routes(routes!(profiles, add_profile))
        .routes(routes!(change_profile, remove_profile))
        .routes(routes!(open_profile))
        .routes(routes!(close_profile))
        .routes(routes!(keep, unkeep))
        .routes(routes!(progress, forget))
        .routes(routes!(play))
        .routes(routes!(stop))
        .routes(routes!(trust))
        .routes(routes!(devices))
        .routes(routes!(dismiss))
        .merge(
            OpenApiRouter::new()
                .routes(routes!(approve))
                .routes(routes!(change_password))
                .routes(routes!(set_pin, remove_pin))
                .route_layer(from_fn(trusted)),
        )
        .merge(administration().route_layer(from_fn(administrator)))
}

/// Only for the administrator.
fn administration() -> OpenApiRouter<App> {
    let changes = OpenApiRouter::new()
        .routes(routes!(add_source))
        .routes(routes!(remove_source))
        .routes(routes!(connect_metadata, disconnect_metadata))
        .routes(routes!(add_account))
        .routes(routes!(remove_account))
        .routes(routes!(reset_account))
        .routes(routes!(share_account));
    OpenApiRouter::new()
        .routes(routes!(sources))
        .routes(routes!(refresh_source))
        .routes(routes!(metadata))
        .routes(routes!(accounts))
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
    let part = axum::routing::get(part).route_layer(signed_in);
    let router = router.route("/api/stream/{id}/{name}", part).with_state(app);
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
