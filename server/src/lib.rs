//! Canapp: live TV, films and series from several sources, in one catalogue.

/// Who uses the server: accounts, signing in, and the profiles of the people.
pub mod accounts;
/// The HTTP API used by the apps, and the web app itself.
pub mod api;
/// What the sources offer, understood: names read, entries matched into titles,
/// and what the screens show.
pub mod catalogue;
/// What people keep on their devices to watch without the server.
pub mod downloads;
/// What The Movie Database says about our titles: descriptions, platforms and
/// suggestions.
pub mod metadata;
/// Playing a version: FFmpeg, the connections to the sources, the tracks.
pub mod playback;
/// The subscriptions and files the catalogue comes from, and keeping them fresh.
pub mod sources;
/// The catalogue on disk, in SQLite.
pub mod store;
