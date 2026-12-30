//! Finding something to watch: the first screen, search, the pages of titles and
//! the channels with their programmes.

use super::{Answer, App, Failure, Mine, Personal, ProfileQuery, TitleQuery, personal};
use crate::accounts::auth::Visitor;
use crate::catalogue::browse::{Channel, Episodes, Group, Home, Page, Schedule, Showing};
use crate::catalogue::entry::{Kind, Programme};
use crate::metadata::platforms::Platform;
use crate::sources::reach::may_be_public;
use crate::store::{Search, Sort, Title, Viewer};
use axum::Json;
use axum::extract::{Extension, Query, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use std::collections::BTreeMap;
use utoipa::{IntoParams, ToSchema};

personal!(
    Query<SearchQuery>,
    Json<PlatformOrder>,
    Query<ProgrammesQuery>,
    Query<KindQuery>,
    Query<PlatformsQuery>,
    Query<ChannelsQuery>,
    Query<EveningQuery>
);

/// Everything on the first screen.
#[utoipa::path(get, path = "/api/home", params(ProfileQuery), responses((status = 200, body = Home)))]
pub(super) async fn home(State(app): State<App>, Mine(view, Query(q)): Mine<Query<ProfileQuery>>) -> Answer<Home> {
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
pub(super) struct SearchQuery {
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
pub(super) async fn search(Mine(view, Query(q)): Mine<Query<SearchQuery>>) -> Answer<Vec<Title>> {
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
pub(super) struct ProgrammesQuery {
    profile: i64,
    /// Words of the name.
    q: String,
}

/// Programmes of the channels, by name.
#[utoipa::path(get, path = "/api/search/programmes", params(ProgrammesQuery), responses((status = 200, body = [Showing])))]
pub(super) async fn search_programmes(Mine(view, Query(q)): Mine<Query<ProgrammesQuery>>) -> Answer<Vec<Showing>> {
    Ok(Json(view.read().search_programmes(q.profile, &q.q)?))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub(super) struct KindQuery {
    profile: i64,
    kind: Kind,
}

/// The genres of films or series, largest first.
#[utoipa::path(get, path = "/api/genres", params(KindQuery), responses((status = 200, body = [Group])))]
pub(super) async fn genres(Mine(view, Query(q)): Mine<Query<KindQuery>>) -> Answer<Vec<Group>> {
    Ok(Json(view.read().genres(q.kind)?))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub(super) struct PlatformsQuery {
    profile: i64,
    /// Only those that offer films, or series.
    kind: Option<Kind>,
}

/// The streaming platforms of this person's country, in their order.
#[utoipa::path(get, path = "/api/platforms", params(PlatformsQuery), responses((status = 200, body = [Platform])))]
pub(super) async fn platforms(Mine(view, Query(q)): Mine<Query<PlatformsQuery>>) -> Answer<Vec<Platform>> {
    Ok(Json(view.read().platforms(q.profile, q.kind)?))
}

#[derive(Deserialize, ToSchema)]
pub(super) struct PlatformOrder {
    profile: i64,
    /// Numbers of platforms. Those left out come after.
    order: Vec<u32>,
}

/// Puts the platforms in the order this person likes.
#[utoipa::path(put, path = "/api/platforms", request_body = PlatformOrder, responses((status = 204)))]
pub(super) async fn order_platforms(
    State(app): State<App>,
    Mine(_, Json(p)): Mine<Json<PlatformOrder>>,
) -> Result<StatusCode, Failure> {
    app.store.write(move |store| store.order_platforms(p.profile, &p.order)).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Every known country, those with the most channels first.
#[utoipa::path(get, path = "/api/markets", responses((status = 200, body = [Group])))]
pub(super) async fn markets(State(app): State<App>, Extension(visitor): Extension<Visitor>) -> Answer<Vec<Group>> {
    // Asked before there is a profile, which has a country.
    Ok(Json(app.store.seen_by(Viewer { account: visitor.account.id, child: false }).markets()?))
}

/// The page of a film, series or channel.
#[utoipa::path(get, path = "/api/title", params(TitleQuery), responses((status = 200, body = Page), (status = 404)))]
pub(super) async fn title(
    State(app): State<App>,
    Mine(view, Query(q)): Mine<Query<TitleQuery>>,
) -> Result<Response, Failure> {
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
pub(super) async fn similar(
    State(app): State<App>,
    Mine(view, Query(q)): Mine<Query<TitleQuery>>,
) -> Answer<Vec<Title>> {
    app.metadata.ask_what_is_like(&q.id).await;
    Ok(Json(view.read().similar(&q.id)?))
}

/// The episodes of a series: at first those there should be, then those that the
/// sources have.
#[utoipa::path(get, path = "/api/episodes", params(TitleQuery), responses((status = 200, body = Episodes)))]
pub(super) async fn episodes(
    State(app): State<App>,
    Mine(view, Query(q)): Mine<Query<TitleQuery>>,
) -> Answer<Episodes> {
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
pub(super) async fn picture(
    State(app): State<App>,
    Mine(view, Query(q)): Mine<Query<TitleQuery>>,
) -> Result<Response, Failure> {
    let (image, public) = {
        let store = view.read();
        // It may be a source of this account that says where the picture is.
        let personal = store.versions(&q.id)?.iter().any(|v| v.personal);
        (store.title(&q.id)?.and_then(|t| t.image), personal && !store.allows_local_sources())
    };
    let url = image.and_then(|u| reqwest::Url::parse(&u).ok()).filter(|u| u.scheme().starts_with("http"));
    let url = url.filter(|u| !public || may_be_public(u));
    let Some(url) = url else { return Ok(StatusCode::NOT_FOUND.into_response()) };
    let answer = app.pictures.of(public).get(url).send().await.and_then(|r| r.error_for_status());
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
pub(super) struct ChannelsQuery {
    profile: i64,
    market: String,
    /// Event channels instead of the others.
    #[serde(default)]
    event: bool,
}

/// The channels of a country, with what is on.
#[utoipa::path(get, path = "/api/channels", params(ChannelsQuery), responses((status = 200, body = [Channel])))]
pub(super) async fn channels(Mine(view, Query(q)): Mine<Query<ChannelsQuery>>) -> Answer<Vec<Channel>> {
    Ok(Json(view.read().channels(q.profile, &q.market, q.event)?))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub(super) struct EveningQuery {
    profile: i64,
    market: String,
    /// When the evening starts for this person, in Unix seconds.
    from: i64,
}

/// The evening programmes of the channels of a country, by title.
#[utoipa::path(get, path = "/api/evening", params(EveningQuery), responses((status = 200, body = BTreeMap<String, Vec<Programme>>)))]
pub(super) async fn evening(
    Mine(view, Query(q)): Mine<Query<EveningQuery>>,
) -> Answer<BTreeMap<String, Vec<Programme>>> {
    Ok(Json(view.read().evening(&q.market, q.from)?))
}

/// The programmes of a channel, from the first that can be watched again.
#[utoipa::path(get, path = "/api/schedule", params(TitleQuery), responses((status = 200, body = Schedule)))]
pub(super) async fn schedule(
    State(app): State<App>,
    Mine(view, Query(q)): Mine<Query<TitleQuery>>,
) -> Answer<Schedule> {
    // What is known is better than nothing.
    if let Err(e) = app.refresher.ask_past(view.viewer, &q.id).await {
        eprintln!("asking for the past programmes of {}: {e:#}", q.id);
    }
    Ok(Json(view.read().schedule(&q.id)?))
}
