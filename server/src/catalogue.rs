//! The catalogue as the parts of the server share it. Matching everything again
//! takes seconds. Meanwhile, reading continues with what was there before, and
//! whoever wants to change something waits without holding anyone else up.

use crate::store::Store;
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

    /// For questions that are answered quickly. Changing anything fails.
    pub fn read(&self) -> MutexGuard<'_, Store> {
        self.reader.lock().unwrap()
    }

    pub async fn write<T: Send + 'static>(
        self: &Arc<Self>,
        change: impl FnOnce(&mut Store) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let this = self.clone();
        tokio::task::spawn_blocking(move || change(&mut this.writer.lock().unwrap())).await?
    }
}
