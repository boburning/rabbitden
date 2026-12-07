use super::{
    AndroidRaHashPageImport, Capture, MAX_PUBLIC_HTML_BYTES, PUBLIC_HTML_SIZE_ERROR,
    decode_saved_hash_page, invalid, parse_capture_time,
};
use crate::{
    AndroidTreeAddress, Error, Library, Result, inventory,
    store::{
        android_inventory::{InventoryDocument, inventory_document},
        provider_document_key,
    },
};
use jiff::Timestamp;
use sqlx::SqliteConnection;
use std::{io::Read, path::Path};

pub struct PreparedAndroidRaHashPage<'library> {
    library: &'library Library,
    revision: i64,
    capture: Capture,
    digest: String,
}

impl Library {
    /// Resolve a tree address only for an HTML document in its saved inventory.
    pub async fn android_hash_page_address(
        &self,
        root_id: &str,
        document_id: &[u16],
    ) -> Result<Option<AndroidTreeAddress>> {
        let key = provider_document_key(document_id)?;
        let mut read = self.pool.acquire().await?;
        if hash_page_document(&mut read, root_id, &key)
            .await?
            .is_none()
        {
            return Ok(None);
        }
        drop(read);
        self.android_tree_address(root_id).await.map(Some)
    }

    /// Parse one saved page through the platform's current retained grant.
    /// The platform must confirm successful descriptor completion before publishing.
    pub async fn prepare_android_ra_hash_page(
        &self,
        root_id: &str,
        document_id: &[u16],
        captured_at: &str,
        reader: impl Read + Send + 'static,
    ) -> Result<Option<PreparedAndroidRaHashPage<'_>>> {
        let time = parse_capture_time(captured_at)?;
        let key = provider_document_key(document_id)?;
        let mut read = self.pool.begin().await?;
        let revision = inventory::published_revision(&mut read).await?;
        let document = hash_page_document(&mut read, root_id, &key).await?;
        read.commit().await?;
        let Some(document) = document else {
            return Ok(None);
        };
        let (capture, digest) =
            tokio::task::spawn_blocking(move || read_hash_page(reader, document, time)).await??;
        Ok(Some(PreparedAndroidRaHashPage {
            library: self,
            revision,
            capture,
            digest,
        }))
    }
}

impl PreparedAndroidRaHashPage<'_> {
    /// Publish only if the retained selection's inventory revision is still current.
    pub async fn complete(self) -> Result<AndroidRaHashPageImport> {
        let imported = self
            .library
            .publish_ra_capture(self.capture, self.digest, Some(self.revision), None)
            .await?;
        Ok(AndroidRaHashPageImport::Imported {
            page_game_id: imported.page_game_id,
            updated: imported.updated,
        })
    }
}

async fn hash_page_document(
    read: &mut SqliteConnection,
    root_id: &str,
    key: &[u8],
) -> Result<Option<InventoryDocument>> {
    Ok(inventory_document(read, root_id, key)
        .await?
        .filter(|document| {
            Path::new(&document.display_name)
                .extension()
                .is_some_and(|ext| {
                    ext.eq_ignore_ascii_case("html") || ext.eq_ignore_ascii_case("htm")
                })
        }))
}

fn read_hash_page(
    reader: impl Read,
    document: InventoryDocument,
    time: Timestamp,
) -> Result<(Capture, String)> {
    let expected = document
        .declared_size
        .map(u64::try_from)
        .transpose()
        .map_err(|_| Error::InvalidStoredValue("Invalid Android hash page size".into()))?;
    let limit = MAX_PUBLIC_HTML_BYTES as u64;
    if expected.is_some_and(|size| size > limit) {
        return Err(invalid(PUBLIC_HTML_SIZE_ERROR));
    }
    let mut bytes = Vec::new();
    reader
        .take(expected.unwrap_or(limit) + 1)
        .read_to_end(&mut bytes)
        .map_err(Error::ProviderRead)?;
    let size = bytes.len() as u64;
    if size > limit {
        return Err(invalid(PUBLIC_HTML_SIZE_ERROR));
    }
    if expected.is_some_and(|expected| expected != size) {
        return Err(Error::LibraryChanged);
    }
    decode_saved_hash_page(&bytes, time)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AndroidInventoryFile, storage::DocumentTree};
    use std::io::Cursor;

    const DOCUMENT: &[u16] = &[0x61];
    const CAPTURED_AT: &str = "2026-01-01T00:00:00Z";
    const PAGE: &str = r#"<!doctype html><html><head>
<link rel="canonical" href="https://retroachievements.org/game/73/hashes">
<meta name="description" content="View the 1 supported game hash registered for Demo achievements.">
</head><body><script type="application/json" data-page="app">
{"component":"game/[game]/hashes","url":"/game/73/hashes",
"props":{"game":{"id":73,"title":"Demo","system":{"id":7}},
"hashes":[{"md5":"00112233445566778899aabbccddeeff","labels":[]}]}}
</script></body></html>"#;

    #[tokio::test]
    async fn only_a_completed_read_from_current_inventory_can_publish() {
        let directory = tempfile::tempdir().unwrap();
        let library = Library::open(directory.path().join("library.sqlite3"))
            .await
            .unwrap();
        let tree = DocumentTree::new("com.example.documents", &[0x62]).unwrap();
        let file = || {
            Ok(AndroidInventoryFile {
                document_id: DOCUMENT.to_vec(),
                display_name: "Supported.HTML".into(),
                declared_size: Some(PAGE.len() as u64),
            })
        };
        let root = library
            .publish_android_tree_inventory(&tree, None, directory.path(), [file()])
            .await
            .unwrap();
        let prepare = || {
            library.prepare_android_ra_hash_page(&root, DOCUMENT, CAPTURED_AT, Cursor::new(PAGE))
        };
        let initial_revision = library.library_overview().await.unwrap().revision;
        drop(prepare().await.unwrap().unwrap());
        assert_eq!(
            library.library_overview().await.unwrap().revision,
            initial_revision
        );
        let stale = prepare().await.unwrap().unwrap();
        library
            .publish_android_inventory(&root, directory.path(), [])
            .await
            .unwrap();
        assert!(matches!(stale.complete().await, Err(Error::LibraryChanged)));
        assert!(prepare().await.unwrap().is_none());
        assert!(
            library
                .android_hash_page_address(&root, DOCUMENT)
                .await
                .unwrap()
                .is_none()
        );
        library
            .publish_android_inventory(&root, directory.path(), [file()])
            .await
            .unwrap();
        assert!(matches!(
            library
                .prepare_android_ra_hash_page(&root, DOCUMENT, CAPTURED_AT, Cursor::new("short"))
                .await,
            Err(Error::LibraryChanged)
        ));
        assert!(matches!(
            prepare().await.unwrap().unwrap().complete().await.unwrap(),
            AndroidRaHashPageImport::Imported {
                page_game_id: 73,
                updated: true
            }
        ));
        assert!(matches!(
            prepare().await.unwrap().unwrap().complete().await.unwrap(),
            AndroidRaHashPageImport::Imported {
                page_game_id: 73,
                updated: false
            }
        ));
    }
}
