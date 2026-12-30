use anyhow::{Context, Result};
use canapp::accounts::{AccountKind, Hashed};
use canapp::api::{self, App};
use canapp::catalogue::Catalogue;
use canapp::catalogue::entry::Entry;
use canapp::catalogue::rules::Rules;
use canapp::metadata::tmdb;
use canapp::sources::NewSource;
use canapp::sources::xtream::{Client, Login};
use canapp::store::Store;
use clap::{Parser, Subcommand};
use rand::distr::{Alphanumeric, SampleString};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Instant;
use tokio::signal::unix::{SignalKind, signal};

#[derive(Parser)]
#[command(about = "Your live TV, films and series in one place")]
struct Cli {
    /// Where the catalogue is kept.
    #[arg(long, default_value = "canapp.db", env = "CANAPP_DB")]
    db: PathBuf,
    /// The key that encrypts the logins, made the first time. By default next to
    /// the catalogue, with ".key" added to its name.
    #[arg(long, env = "CANAPP_KEY")]
    key: Option<PathBuf>,
    /// Naming rules to use instead of the built-in ones.
    #[arg(long)]
    rules: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Import the catalogue of an Xtream-compatible source.
    ImportXtream {
        #[arg(long)]
        name: String,
        #[arg(long)]
        url: String,
        #[arg(long)]
        username: String,
        #[arg(env = "CANAPP_SOURCE_PASSWORD", hide_env_values = true)]
        password: String,
        /// Market of names without a prefix, such as "fr".
        #[arg(long)]
        market: Option<String>,
        /// Accept a catalogue much smaller than the previous one.
        #[arg(long)]
        allow_drop: bool,
    },
    /// Import entries from a JSON file.
    ImportFile {
        #[arg(long)]
        name: String,
        #[arg(long)]
        market: Option<String>,
        file: PathBuf,
    },
    /// Import a TV guide in XMLTV format, or programmes from a JSON file.
    ImportGuide {
        #[arg(long)]
        name: String,
        file: PathBuf,
    },
    /// Add a source, or change its login. It is read as JSON from standard input,
    /// so that the login appears in no list of processes: {"name", "url",
    /// "username", "password", "market", "streams"}. The server reads the
    /// catalogue when it starts.
    AddSource,
    /// Remove a source with its channels, films and series.
    RemoveSource { name: String },
    /// Show what the matching did.
    Report,
    /// Give an account a new password, and print it. The server can stay on.
    ResetPassword {
        /// The administrator by default.
        account: Option<String>,
    },
    /// Start the server.
    Serve {
        #[arg(long, default_value = "127.0.0.1:8100")]
        listen: SocketAddr,
        /// Folder of the built web app.
        #[arg(long, env = "CANAPP_PAGES")]
        pages: Option<PathBuf>,
        /// Accept addresses of this network in the subscriptions that people add for
        /// themselves. Otherwise, only the administrator can use them.
        #[arg(long, env = "CANAPP_LOCAL_SOURCES")]
        local_sources: bool,
        /// Address of the metadata service.
        #[arg(long, env = "CANAPP_METADATA", default_value = tmdb::ADDRESS, hide = true)]
        metadata: String,
    },
    /// Print the description of the API, from which clients are generated.
    Api,
}

fn read_json<T: serde::de::DeserializeOwned>(path: &PathBuf) -> Result<T> {
    let file = std::fs::File::open(path).with_context(|| path.display().to_string())?;
    Ok(serde_json::from_reader(std::io::BufReader::new(file))?)
}

fn report(store: &Store) -> Result<()> {
    println!("{:<8}{:>9}{:>9}{:>12}{:>11}{:>14}", "", "entries", "titles", "separators", "wrong ids", "other titles");
    for c in store.counts()? {
        println!(
            "{:<8}{:>9}{:>9}{:>12}{:>11}{:>14}",
            c.kind.as_str(),
            c.entries,
            c.titles,
            c.separators,
            c.wrong_ids,
            c.other_titles
        );
    }
    Ok(())
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    if let Command::Api = cli.command {
        print!("{}", api::description());
        return Ok(());
    }
    let rules = match &cli.rules {
        Some(path) => Rules::parse(&std::fs::read_to_string(path).with_context(|| path.display().to_string())?)?,
        None => Rules::default(),
    };
    let key = cli.key.unwrap_or_else(|| {
        let mut name = cli.db.clone().into_os_string();
        name.push(".key");
        name.into()
    });
    let mut store = Store::open(&cli.db, &key, rules)?;
    let started = Instant::now();
    match cli.command {
        Command::ImportXtream { name, url, username, password, market, allow_drop } => {
            let entries = Client::new(Login { url, username, password, public: false })?.catalogue().await?;
            println!("received {} entries in {:.1?}", entries.len(), started.elapsed());
            store.import(&name, market.as_deref(), &entries, allow_drop)?;
        }
        Command::ImportFile { name, market, file } => {
            let entries: Vec<Entry> = read_json(&file)?;
            store.import(&name, market.as_deref(), &entries, false)?;
        }
        Command::ImportGuide { name, file } => {
            let programmes = if file.extension().is_some_and(|e| e == "json") {
                read_json(&file)?
            } else {
                let input = std::io::BufReader::new(std::fs::File::open(&file)?);
                canapp::sources::xmltv::read(input, &store.guides()?, canapp::store::now() - 86400)?
            };
            let source = store.source_named(&name)?.with_context(|| format!("no source named {name}"))?;
            store.set_guide(source, &programmes)?;
        }
        Command::Report => {}
        Command::RemoveSource { name } => {
            let source = store.source_named(&name)?.with_context(|| format!("no source named {name}"))?;
            store.remove_source(None, source)?;
        }
        Command::AddSource => {
            let mut source: NewSource = serde_json::from_reader(std::io::stdin()).context("reading the source")?;
            // Refused here rather than at the next start.
            let login = source.login().context("the address, the username or the password is missing")?;
            anyhow::ensure!(login.is_allowed(), "this is not an address: {}", source.url);
            let known = store.sources(None)?.into_iter().find(|s| s.name == source.name.trim());
            // Another login does not change who may use it.
            source.accounts = source.accounts.or(known.as_ref().and_then(|s| s.accounts.clone()));
            store.save_source(None, known.map(|s| s.id), &source)?;
            println!("added {}", source.name);
            return Ok(());
        }
        Command::ResetPassword { account } => {
            let accounts = store.accounts()?;
            let found = match &account {
                Some(name) => store.account_named(name)?.map(|(account, _)| account),
                None => accounts.into_iter().find(|a| a.kind == AccountKind::Admin),
            };
            let found = found.context("there is no such account")?;
            let password = Alphanumeric.sample_string(&mut rand::rng(), 12);
            let hash = Hashed::new(password.clone()).await?.context("the password is long enough")?;
            store.set_password(found.id, &hash)?;
            println!("The new password of {} is {password}", found.name);
            return Ok(());
        }
        Command::Api => unreachable!("handled before opening the catalogue"),
        Command::Serve { listen, pages, local_sources, metadata } => {
            if local_sources {
                store.allow_local_sources();
            }
            let listener = tokio::net::TcpListener::bind(listen).await?;
            println!("listening on http://{}", listener.local_addr()?);
            let app = App::new(Catalogue::new(store)?, &metadata).await?;
            tokio::spawn(app.metadata().keep_learning());
            tokio::spawn(app.refresher().keep_fresh());
            // Leaving normally ends the streams and deletes the received video.
            let mut asked_to_stop = signal(SignalKind::terminate())?;
            tokio::select! {
                served = axum::serve(listener, api::router(app, pages.as_deref())) => served?,
                _ = asked_to_stop.recv() => {}
                _ = tokio::signal::ctrl_c() => {}
            }
            return Ok(());
        }
    }
    println!("done in {:.1?}\n", started.elapsed());
    report(&store)
}
