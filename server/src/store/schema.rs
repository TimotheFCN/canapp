//! The tables of the catalogue, and the views through which each person sees
//! only what is for them.

/// What makes a catalogue, step by step. A step that was published never
/// changes: new ones bring older catalogues up to date.
pub(super) const STEPS: [&str; 4] = [FIRST, SECOND, THIRD, FOURTH];

const FIRST: &str = "
CREATE TABLE source (
    id        INTEGER PRIMARY KEY,
    name      TEXT NOT NULL UNIQUE,
    account_id INTEGER REFERENCES account(id) ON DELETE CASCADE, -- who it is for; NULL: everyone
    market    TEXT,                  -- for names that do not say
    login     BLOB,                  -- xtream::Login, encrypted; NULL: imported from a file
    streams   INTEGER NOT NULL DEFAULT 1, -- allowed at the same time
    refreshed INTEGER,
    error     TEXT                   -- why the last refresh failed
);
CREATE TABLE entry (
    id        INTEGER PRIMARY KEY,
    source_id INTEGER NOT NULL REFERENCES source(id) ON DELETE CASCADE,
    kind      TEXT NOT NULL,
    remote_id TEXT NOT NULL,
    data      TEXT NOT NULL,         -- Entry, as received
    UNIQUE (source_id, kind, remote_id)
);
-- What a source says about one film or series when asked. Survives a refresh.
CREATE TABLE answer (
    entry_id INTEGER PRIMARY KEY REFERENCES entry(id) ON DELETE CASCADE,
    fetched  INTEGER NOT NULL,
    details  TEXT NOT NULL,          -- entry::Details
    episodes TEXT NOT NULL           -- [entry::Episode]
);
CREATE TABLE programme (
    id        INTEGER PRIMARY KEY,
    source_id INTEGER NOT NULL REFERENCES source(id) ON DELETE CASCADE,
    guide     TEXT NOT NULL,
    start     INTEGER NOT NULL,
    stop      INTEGER NOT NULL,
    data      TEXT NOT NULL,         -- entry::Programme
    UNIQUE (guide, start, source_id)
);
CREATE VIRTUAL TABLE programme_search
    USING fts5 (name, content = '', contentless_delete = 1, detail = none, tokenize = \"unicode61 remove_diacritics 0\");
CREATE TRIGGER programme_gone AFTER DELETE ON programme
    BEGIN DELETE FROM programme_search WHERE rowid = old.id; END;
CREATE TABLE setting (
    name  TEXT PRIMARY KEY,
    value BLOB NOT NULL              -- encrypted
) WITHOUT ROWID;
-- What the metadata service said, and when: it may not be kept for long.
CREATE TABLE known (
    kind     TEXT NOT NULL,
    tmdb     INTEGER NOT NULL,
    language TEXT NOT NULL,
    fetched  INTEGER NOT NULL,
    data     TEXT,                   -- identify::Known; NULL: no such ID
    PRIMARY KEY (kind, tmdb)
);
CREATE TABLE season (
    tmdb     INTEGER NOT NULL,
    number   INTEGER NOT NULL,
    language TEXT NOT NULL,
    fetched  INTEGER NOT NULL,
    data     TEXT NOT NULL,          -- [tmdb::Episode]
    PRIMARY KEY (tmdb, number)
);
-- Names to look for in the metadata service, for lack of a good ID.
CREATE TABLE lookup (
    kind    TEXT NOT NULL,
    key     TEXT NOT NULL,
    year    INTEGER NOT NULL,
    name    TEXT NOT NULL,
    fetched INTEGER,                 -- NULL: not yet
    PRIMARY KEY (kind, key, year)
) WITHOUT ROWID;
-- The real length of films, seen when they were played.
CREATE TABLE measured (
    entry_id INTEGER PRIMARY KEY REFERENCES entry(id) ON DELETE CASCADE,
    seconds  INTEGER NOT NULL
);

-- Computed from the tables above, and rebuilt whenever they change.
CREATE TABLE title (
    rowid    INTEGER PRIMARY KEY,
    id       TEXT NOT NULL UNIQUE,   -- identify::Identity
    kind     TEXT NOT NULL,
    name     TEXT NOT NULL,
    key      TEXT NOT NULL,
    year     INTEGER,
    market   TEXT,
    event    INTEGER NOT NULL,
    adult    INTEGER NOT NULL,
    guide    TEXT,
    image    TEXT,
    added    INTEGER NOT NULL,
    position INTEGER NOT NULL,       -- the order chosen by the sources
    details  TEXT NOT NULL,          -- entry::Details
    shared   INTEGER NOT NULL,       -- some version is for everyone
    children INTEGER NOT NULL,       -- known to be for them; channels never are
    votes    INTEGER NOT NULL,       -- how well known it is
    versions INTEGER NOT NULL
);
CREATE INDEX title_recent ON title (kind, event, year DESC, added DESC);
CREATE INDEX title_name ON title (kind, event, key);
CREATE INDEX title_guide ON title (guide) WHERE guide IS NOT NULL;
CREATE TABLE title_genre (
    genre TEXT NOT NULL,
    title INTEGER NOT NULL REFERENCES title(rowid) ON DELETE CASCADE,
    PRIMARY KEY (genre, title)
) WITHOUT ROWID;
CREATE INDEX genre_title ON title_genre (title);
CREATE TABLE version (
    entry_id INTEGER PRIMARY KEY REFERENCES entry(id) ON DELETE CASCADE,
    title_id TEXT NOT NULL,
    owner    INTEGER,                -- the account of its source
    data     TEXT NOT NULL,          -- Version
    rank     INTEGER NOT NULL
);
CREATE INDEX version_title ON version (title_id, rank);
CREATE VIRTUAL TABLE title_search USING fts5 (names, people, tokenize = \"unicode61 remove_diacritics 0\");

CREATE TABLE account (
    id       INTEGER PRIMARY KEY AUTOINCREMENT,
    name     TEXT NOT NULL,
    key      TEXT NOT NULL UNIQUE,   -- of the name, as text::key makes it
    password TEXT NOT NULL,          -- its Argon2 hash
    kind     TEXT NOT NULL           -- accounts::AccountKind
);
CREATE UNIQUE INDEX account_admin ON account(kind) WHERE kind = 'admin';
-- Signed-in devices, by the SHA-256 of their cookie.
CREATE TABLE device (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    account_id INTEGER NOT NULL REFERENCES account(id) ON DELETE CASCADE,
    token      BLOB NOT NULL UNIQUE,
    name       TEXT NOT NULL,
    added      INTEGER NOT NULL,
    seen       INTEGER NOT NULL
);
CREATE TABLE profile (
    id       INTEGER PRIMARY KEY AUTOINCREMENT,
    account_id INTEGER NOT NULL REFERENCES account(id) ON DELETE CASCADE,
    name     TEXT NOT NULL,
    colour   INTEGER NOT NULL,       -- index in the apps' palette
    language TEXT NOT NULL,          -- of the interface
    market   TEXT NOT NULL,          -- whose channels come first
    child    INTEGER NOT NULL,       -- only sees what is for children
    pin      TEXT,                   -- its Argon2 hash, to keep others out
    original INTEGER NOT NULL        -- prefers the original sound
);
-- entry_id remembers what was played, to find the title again if better
-- matching gives it another identity.
CREATE TABLE watch (
    profile_id INTEGER NOT NULL REFERENCES profile(id) ON DELETE CASCADE,
    title_id   TEXT NOT NULL,
    season     INTEGER NOT NULL,     -- 0 for a film
    number     INTEGER NOT NULL,
    entry_id   INTEGER NOT NULL,
    position   INTEGER NOT NULL,     -- seconds
    duration   INTEGER NOT NULL,
    updated    INTEGER NOT NULL,
    PRIMARY KEY (profile_id, title_id, season, number)
) WITHOUT ROWID;
CREATE TABLE favourite (
    profile_id INTEGER NOT NULL REFERENCES profile(id) ON DELETE CASCADE,
    title_id   TEXT NOT NULL,
    entry_id   INTEGER NOT NULL,
    added      INTEGER NOT NULL,
    PRIMARY KEY (profile_id, title_id)
) WITHOUT ROWID;
";

const SECOND: &str = "
-- What is in the file of a film, or in those of a series.
CREATE TABLE file (
    entry_id INTEGER PRIMARY KEY REFERENCES entry(id) ON DELETE CASCADE,
    played   INTEGER NOT NULL,       -- seen by us, and not only declared
    data     TEXT NOT NULL           -- entry::Technical
);
-- Sources are asked again, now that this is kept.
UPDATE answer SET fetched = 0;
-- A channel is not something to finish.
DELETE FROM watch WHERE title_id LIKE 'live:%';

-- Lists of the metadata service: what is popular now, what is like a title.
CREATE TABLE list (
    name    TEXT PRIMARY KEY,
    fetched INTEGER NOT NULL,
    data    TEXT NOT NULL            -- [title.id], best first
) WITHOUT ROWID;
-- The streaming platforms of a country, and what they offer.
CREATE TABLE platform (
    region   TEXT NOT NULL,
    id       INTEGER NOT NULL,
    name     TEXT NOT NULL,
    logo     TEXT,
    members  TEXT NOT NULL,          -- its numbers in the metadata service: [id]
    position INTEGER NOT NULL,
    fetched  INTEGER,                -- NULL: not yet
    PRIMARY KEY (region, id)
) WITHOUT ROWID;
CREATE TABLE offer (
    region   TEXT NOT NULL,
    platform INTEGER NOT NULL,
    title_id TEXT NOT NULL,
    rank     INTEGER NOT NULL,       -- the most popular first
    PRIMARY KEY (region, platform, title_id)
) WITHOUT ROWID;
-- The platforms in the order this person likes: [platform.id].
ALTER TABLE profile ADD COLUMN platforms TEXT NOT NULL DEFAULT '[]';
CREATE INDEX offer_title ON offer (title_id, region);
CREATE INDEX title_votes ON title (kind, event, votes DESC);
";

const THIRD: &str = "
-- What people keep on their devices. The file is written down here, because it
-- can leave the catalogue meanwhile.
CREATE TABLE download (
    id         TEXT PRIMARY KEY,
    profile_id INTEGER NOT NULL REFERENCES profile(id) ON DELETE CASCADE,
    player     TEXT NOT NULL,        -- the device: playback::Request::player
    source_id  INTEGER NOT NULL REFERENCES source(id) ON DELETE CASCADE,
    entry_id   INTEGER NOT NULL,
    kind       TEXT NOT NULL,
    remote_id  TEXT NOT NULL,
    extension  TEXT,
    quality    TEXT NOT NULL,
    title_id   TEXT NOT NULL,
    season     INTEGER NOT NULL,     -- 0 for a film
    number     INTEGER NOT NULL,
    added      INTEGER NOT NULL,
    seen       INTEGER NOT NULL,     -- when the device last asked about it
    received   INTEGER NOT NULL DEFAULT 0,
    UNIQUE (player, profile_id, title_id, season, number)
) WITHOUT ROWID;
";

const FOURTH: &str = "
-- Accounts add sources too, and name them as they like. A number is never used
-- again: what was kept for a source must not serve another.
CREATE TABLE source_new (
    id        INTEGER PRIMARY KEY AUTOINCREMENT,
    name      TEXT NOT NULL,
    account_id INTEGER REFERENCES account(id) ON DELETE CASCADE, -- who added it; NULL: the administrator
    market    TEXT,                  -- for names that do not say
    login     BLOB,                  -- xtream::Login, encrypted; NULL: imported from a file
    streams   INTEGER NOT NULL DEFAULT 1, -- allowed at the same time
    refreshed INTEGER,
    error     TEXT                   -- why the last refresh failed
);
INSERT INTO source_new SELECT id, name, NULL, market, login, streams, refreshed, error FROM source;
-- Who may use a source. Account 0 stands for those who are still to come.
CREATE TABLE access (
    account_id INTEGER NOT NULL,
    source_id  INTEGER NOT NULL REFERENCES source(id) ON DELETE CASCADE,
    PRIMARY KEY (account_id, source_id)
) WITHOUT ROWID;
INSERT INTO access SELECT account_id, id FROM source WHERE account_id IS NOT NULL;
INSERT INTO access SELECT a.id, s.id FROM source s JOIN (SELECT 0 AS id UNION SELECT id FROM account) a
    WHERE s.account_id IS NULL;
DROP TABLE source;
ALTER TABLE source_new RENAME TO source;
CREATE UNIQUE INDEX source_name ON source (coalesce(account_id, 0), name);

ALTER TABLE account ADD COLUMN may_add_sources INTEGER NOT NULL DEFAULT 1;
-- How many screens it may use at once with the administrator's sources; NULL: any.
ALTER TABLE account ADD COLUMN screens INTEGER;

-- A title is described only by the sources that a person may use: it has a row
-- for each set of them, and `sight` says whose it is.
DROP TABLE title_genre;
DROP TABLE title;
DROP TABLE version;
CREATE TABLE title (
    rowid    INTEGER PRIMARY KEY,
    id       TEXT NOT NULL,          -- identify::Identity
    scope    INTEGER NOT NULL,       -- see sight
    kind     TEXT NOT NULL,
    name     TEXT NOT NULL,
    key      TEXT NOT NULL,
    year     INTEGER,
    market   TEXT,
    event    INTEGER NOT NULL,
    adult    INTEGER NOT NULL,
    guide    TEXT,
    image    TEXT,
    added    INTEGER NOT NULL,
    position INTEGER NOT NULL,       -- the order chosen by the sources
    details  TEXT NOT NULL,          -- entry::Details
    children INTEGER NOT NULL,       -- known to be for them; channels never are
    votes    INTEGER NOT NULL,       -- how well known it is
    versions INTEGER NOT NULL,
    UNIQUE (id, scope)
);
CREATE INDEX title_recent ON title (kind, event, year DESC, added DESC);
CREATE INDEX title_name ON title (kind, event, key);
CREATE INDEX title_guide ON title (guide) WHERE guide IS NOT NULL;
CREATE INDEX title_votes ON title (kind, event, votes DESC);
CREATE TABLE title_genre (
    genre TEXT NOT NULL,
    title INTEGER NOT NULL REFERENCES title(rowid) ON DELETE CASCADE,
    PRIMARY KEY (genre, title)
) WITHOUT ROWID;
CREATE INDEX genre_title ON title_genre (title);
CREATE TABLE version (
    entry_id  INTEGER PRIMARY KEY REFERENCES entry(id) ON DELETE CASCADE,
    title_id  TEXT NOT NULL,
    source_id INTEGER NOT NULL,
    data      TEXT NOT NULL,         -- Version
    rank      INTEGER NOT NULL
);
CREATE INDEX version_title ON version (title_id, rank);
CREATE TABLE sight (
    account_id INTEGER NOT NULL,     -- as in access
    scope      INTEGER NOT NULL,
    PRIMARY KEY (account_id, scope)
) WITHOUT ROWID;
";

/// On the connection that reads, these names stand for what the viewer may see,
/// so that no question can forget it. The server itself sees everything.
pub(super) const VIEWS: &str = "
CREATE TEMP VIEW version AS SELECT * FROM main.version v
    WHERE (viewer() IS NULL
            OR EXISTS (SELECT 1 FROM access a WHERE a.account_id = viewer() AND a.source_id = v.source_id))
        AND (NOT child() OR EXISTS (SELECT 1 FROM main.title t JOIN sight s ON s.scope = t.scope
            WHERE t.id = v.title_id AND t.children AND s.account_id = viewer()));
CREATE TEMP VIEW title AS SELECT * FROM main.title t
    WHERE (viewer() IS NULL
            OR EXISTS (SELECT 1 FROM sight s WHERE s.account_id = viewer() AND s.scope = t.scope))
        AND (NOT child() OR children);
CREATE TEMP VIEW programme AS SELECT * FROM main.programme p
    WHERE viewer() IS NULL
        OR EXISTS (SELECT 1 FROM access a WHERE a.account_id = viewer() AND a.source_id = p.source_id);
";
