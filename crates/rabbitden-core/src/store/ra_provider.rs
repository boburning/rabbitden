use super::{
    provider_document_key,
    ra_identity::{NES_SYSTEM_ID, hash_verified_nes, probe},
};
use crate::{Error, Library, RaHashProbe, RaHashStatus, Result};
use rabbitden_rcheevos::MAX_INES_BYTES;
use sha2::{Digest, Sha256};
use std::io::Read;

struct ProviderProbeSource {
    copy_id: String,
    locator: String,
    size_bytes: i64,
    sha256: String,
}

impl ProviderProbeSource {
    fn matches(&self, current: &Self) -> bool {
        self.copy_id == current.copy_id
            && self.locator == current.locator
            && self.size_bytes == current.size_bytes
            && self.sha256 == current.sha256
    }
}

impl Library {
    /// Probe a previous Android document observation using a freshly opened reader.
    /// The platform owns the retained grant, opens the selected document, and checks
    /// any provider error before using the result. The core never reopens a URI.
    /// A document without a saved byte observation has no probe result.
    pub async fn probe_android_ra_hash(
        &self,
        root_id: &str,
        document_id: &[u16],
        system_id: u32,
        reader: impl Read + Send + 'static,
    ) -> Result<Option<RaHashProbe>> {
        let key = provider_document_key(document_id)?;
        let Some(source) = self.provider_probe_source(root_id, &key).await? else {
            return Ok(None);
        };
        if system_id != NES_SYSTEM_ID {
            return Ok(Some(probe(
                &source.copy_id,
                system_id,
                RaHashStatus::UnsupportedSystem,
            )));
        }
        let (source, result) = tokio::task::spawn_blocking(move || {
            let result = analyze_provider_nes(reader, &source);
            (source, result)
        })
        .await?;
        let current = self.provider_probe_source(root_id, &key).await?;
        let result = if current.is_some_and(|current| source.matches(&current)) {
            result?
        } else {
            RaHashStatus::CopyChanged
        };
        Ok(Some(probe(&source.copy_id, system_id, result)))
    }

    async fn provider_probe_source(
        &self,
        root_id: &str,
        key: &[u8],
    ) -> Result<Option<ProviderProbeSource>> {
        Ok(sqlx::query_as!(
            ProviderProbeSource,
            "SELECT p.copy_id, r.locator, p.size_bytes, p.sha256
             FROM provider_document_observations p JOIN library_roots r ON r.id = p.root_id
             WHERE p.root_id = ? AND p.document_id = ? AND r.storage_kind = 'android_document_tree'",
            root_id, key,
        )
        .fetch_optional(&self.pool)
        .await?)
    }
}

fn analyze_provider_nes(reader: impl Read, source: &ProviderProbeSource) -> Result<RaHashStatus> {
    let size = u64::try_from(source.size_bytes)
        .map_err(|_| Error::InvalidStoredValue("Invalid provider copy size".into()))?;
    if size > MAX_INES_BYTES as u64 {
        return Ok(RaHashStatus::UnsupportedFormat);
    }
    let mut bytes = Vec::with_capacity(size as usize + 1);
    reader
        .take(size + 1)
        .read_to_end(&mut bytes)
        .map_err(Error::ProviderRead)?;
    if bytes.len() as u64 != size || hex::encode(Sha256::digest(&bytes)) != source.sha256 {
        return Ok(RaHashStatus::CopyChanged);
    }
    Ok(hash_verified_nes(&bytes, &source.sha256))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{fingerprint::fingerprint_reader, storage::DocumentTree};
    use std::{
        io::{self, Cursor},
        sync::mpsc,
        time::Duration,
    };
    use tokio::sync::oneshot;

    const DOCUMENT_ID: &[u16] = &[0x61, 0xd800];

    fn image() -> Vec<u8> {
        let mut image = vec![0; 16 + 16_384];
        image[..4].copy_from_slice(b"NES\x1a");
        image[4] = 1;
        image
    }

    async fn record(library: &Library, root: &str, bytes: &[u8]) -> String {
        let fingerprint = fingerprint_reader(bytes, None, || Ok(())).unwrap();
        library
            .record_android_document(root, DOCUMENT_ID, &fingerprint)
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn provider_nes_probe_requires_the_scoped_saved_bytes() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path().join("workspace/library.sqlite3"))
            .await
            .unwrap();
        let tree = DocumentTree::new("example.documents", &[0x31]).unwrap();
        let root = library.register_android_tree(&tree).await.unwrap();
        let other_tree = DocumentTree::new("example.documents", &[0x32]).unwrap();
        let other_root = library.register_android_tree(&other_tree).await.unwrap();
        let original = image();
        let copy = record(&library, &root, &original).await;

        let before = library
            .probe_android_ra_hash(&other_root, DOCUMENT_ID, NES_SYSTEM_ID, io::empty())
            .await
            .unwrap();
        assert!(before.is_none());
        let verified = library
            .probe_android_ra_hash(
                &root,
                DOCUMENT_ID,
                NES_SYSTEM_ID,
                Cursor::new(original.clone()),
            )
            .await
            .unwrap()
            .unwrap();
        assert_eq!(verified.copy_id, copy);
        assert!(
            matches!(verified.result, RaHashStatus::Computed { ra_hash, .. }
            if ra_hash == "ce338fe6899778aacfc28414f2d9498b")
        );

        let mut changed = original.clone();
        changed[16] = 1;
        let mut longer = original.clone();
        longer.push(1);
        for bytes in [changed, longer] {
            let changed = library
                .probe_android_ra_hash(&root, DOCUMENT_ID, NES_SYSTEM_ID, Cursor::new(bytes))
                .await
                .unwrap()
                .unwrap();
            assert!(matches!(changed.result, RaHashStatus::CopyChanged));
        }
    }

    struct DelayedReader {
        input: Cursor<Vec<u8>>,
        started: Option<oneshot::Sender<()>>,
        proceed: mpsc::Receiver<()>,
    }

    impl Read for DelayedReader {
        fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
            if let Some(started) = self.started.take() {
                started.send(()).unwrap();
                self.proceed.recv_timeout(Duration::from_secs(5)).unwrap();
            }
            self.input.read(output)
        }
    }

    #[tokio::test]
    async fn provider_nes_probe_rechecks_an_observation_replaced_during_read() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path().join("workspace/library.sqlite3"))
            .await
            .unwrap();
        let tree = DocumentTree::new("example.documents", &[0x31]).unwrap();
        let root = library.register_android_tree(&tree).await.unwrap();
        let original = image();
        let copy = record(&library, &root, &original).await;
        let (start, started) = oneshot::channel();
        let (proceed, wait) = mpsc::channel();
        let read = DelayedReader {
            input: Cursor::new(original.clone()),
            started: Some(start),
            proceed: wait,
        };
        let old_probe = {
            let library = library.clone();
            let root = root.clone();
            tokio::spawn(async move {
                library
                    .probe_android_ra_hash(&root, DOCUMENT_ID, NES_SYSTEM_ID, read)
                    .await
                    .unwrap()
                    .unwrap()
            })
        };
        started.await.unwrap();
        let mut replacement = original;
        replacement[16] = 1;
        assert_eq!(record(&library, &root, &replacement).await, copy);
        proceed.send(()).unwrap();
        assert!(matches!(
            old_probe.await.unwrap().result,
            RaHashStatus::CopyChanged
        ));
    }
}
