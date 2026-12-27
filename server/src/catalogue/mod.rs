//! The catalogue as the parts of the server share it. Matching everything again
//! takes seconds. Meanwhile, reading continues with what was there before, and
//! whoever wants to change something waits without holding anyone else up.

pub mod browse;
pub mod entry;
pub mod identify;
pub mod parse;
pub mod rules;
pub mod text;

use crate::store::{Store, Viewer};
use anyhow::Result;
use std::sync::{Arc, Mutex, MutexGuard};

pub type Shared = Arc<Catalogue>;

pub struct Catalogue {
    writer: Mutex<Store>,
    reader: Mutex<Store>,
}

impl Catalogue {
    pub fn new(store: Store) -> Result<Shared> {
        let reader = Mutex::new(store.reader()?);
        Ok(Arc::new(Catalogue { writer: Mutex::new(store), reader }))
    }

    /// For questions of the server itself that are answered quickly. Changing
    /// anything fails.
    pub fn read(&self) -> MutexGuard<'_, Store> {
        self.read_for(None)
    }

    /// The same for someone, who only sees what is for them.
    pub fn seen_by(&self, viewer: Viewer) -> MutexGuard<'_, Store> {
        self.read_for(Some(viewer))
    }

    fn read_for(&self, viewer: Option<Viewer>) -> MutexGuard<'_, Store> {
        let store = self.reader.lock().unwrap();
        store.read_for(viewer);
        store
    }

    pub async fn write<T: Send + 'static>(
        self: &Arc<Self>,
        change: impl FnOnce(&mut Store) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let this = self.clone();
        tokio::task::spawn_blocking(move || change(&mut this.writer.lock().unwrap())).await?
    }
}
