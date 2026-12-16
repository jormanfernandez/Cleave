use anyhow::{ensure, Context, Result};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};
use uuid::Uuid;

struct Batch {
    id: Uuid,
    files: Vec<PathBuf>,
}

// At most one pending Explorer drop per window. A web request cannot choose
// paths, or replay an earlier drop after it has been consumed.
#[derive(Clone, Default)]
pub(crate) struct DropInbox(Arc<Mutex<Option<Batch>>>);

impl DropInbox {
    pub fn stage(&self, token: &str, files: Vec<PathBuf>) -> Result<()> {
        let id = Uuid::parse_str(token)?;
        ensure!(
            !files.is_empty() && files.iter().all(|p| !p.as_os_str().is_empty()),
            "Falta el archivo local"
        );
        *self.0.lock().unwrap() = Some(Batch { id, files });
        Ok(())
    }

    pub(super) fn take(&self, token: String) -> Result<Vec<PathBuf>> {
        let id = Uuid::parse_str(&token)?;
        let mut slot = self.0.lock().unwrap();
        let batch = slot
            .take_if(|batch| batch.id == id)
            .context("Volvé a soltar los archivos en Cleave")?;
        Ok(batch.files)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_current_native_batch_can_be_used_and_only_once() -> Result<()> {
        let drops = DropInbox::default();
        let first = Uuid::new_v4().to_string();
        let next = Uuid::new_v4().to_string();
        drops.stage(&first, vec!["a.png".into()])?;
        drops.stage(&next, vec!["b.wav".into()])?;
        assert!(drops.take("a.png".into()).is_err());
        assert!(drops.take(first).is_err());
        assert_eq!(drops.take(next.clone())?, vec![PathBuf::from("b.wav")]);
        assert!(drops.take(next).is_err());
        Ok(())
    }
}
