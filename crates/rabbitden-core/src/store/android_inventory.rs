use super::{Library, provider_document_key, upsert_android_tree};
use crate::{
    Error, Result, backup::file_error, inventory, jobs, paths::try_claim_scan,
    storage::DocumentTree,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{Connection, SqliteConnection};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

/// Metadata reported by a provider about a file under an Android tree grant.
#[derive(Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AndroidInventoryFile {
    pub document_id: Vec<u16>,
    pub display_name: String,
    pub declared_size: Option<u64>,
}

pub(super) struct InventoryDocument {
    pub(super) display_name: String,
    pub(super) declared_size: Option<i64>,
}

pub(super) async fn inventory_document(
    read: &mut SqliteConnection,
    root_id: &str,
    key: &[u8],
) -> Result<Option<InventoryDocument>> {
    Ok(sqlx::query_as!(
        InventoryDocument,
        "SELECT display_name, declared_size FROM android_inventory_files
         WHERE root_id = ? AND document_id = ?",
        root_id,
        key,
    )
    .fetch_optional(read)
    .await?)
}

pub(super) async fn tree_address(
    read: &mut SqliteConnection,
    root_id: &str,
) -> Result<AndroidTreeAddress> {
    let address = sqlx::query_scalar!(
        "SELECT locator FROM library_roots WHERE id = ? AND storage_kind = 'android_document_tree'",
        root_id,
    )
    .fetch_one(read)
    .await?;
    Ok(serde_json::from_str(&address)?)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AndroidInventoryPage {
    pub revision: String,
    pub completed_at: Option<String>,
    pub files: Vec<AndroidInventoryFile>,
    pub next_cursor: Option<String>,
}

/// A provider tree address can be matched to the native device's current grants.
#[derive(Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct AndroidTreeAddress {
    pub authority: String,
    pub document_id: Vec<u16>,
}

#[derive(Debug)]
pub struct AndroidInventoryFolder {
    pub id: String,
    pub display_name: Option<String>,
    pub completed_at: Option<String>,
}

#[derive(Deserialize, Serialize)]
struct Cursor {
    root_id: String,
    revision: i64,
    display_name: String,
    document_id: Vec<u8>,
}

enum InventoryRoot<'a> {
    Registered(&'a str),
    Tree {
        address: &'a DocumentTree<'a>,
        display_name: Option<&'a str>,
    },
}

impl Library {
    /// Read retained folder identities, independently of device grant state.
    pub async fn android_inventory_folders(&self) -> Result<Vec<AndroidInventoryFolder>> {
        let rows = sqlx::query!(
            "SELECT id, android_display_name, last_scanned_at FROM library_roots
             WHERE storage_kind = 'android_document_tree' ORDER BY android_display_name, id",
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| AndroidInventoryFolder {
                id: row.id,
                display_name: row.android_display_name,
                completed_at: row.last_scanned_at,
            })
            .collect())
    }

    /// Resolve one Android folder for the platform's current access check.
    pub async fn android_tree_address(&self, root_id: &str) -> Result<AndroidTreeAddress> {
        let mut read = self.pool.acquire().await?;
        tree_address(&mut read, root_id).await
    }

    /// Publish files reported by a complete Android tree traversal.
    ///
    /// The adapter verifies the retained grant and reports query failures as
    /// errors. It must only exhaust the iterator after a complete traversal.
    /// The staging directory is private application cache, separate from the
    /// selected provider tree.
    pub async fn publish_android_inventory(
        &self,
        root_id: &str,
        staging_directory: &Path,
        files: impl IntoIterator<Item = Result<AndroidInventoryFile>>,
    ) -> Result<u64> {
        let (_, count) = self
            .publish_tree_listing(InventoryRoot::Registered(root_id), staging_directory, files)
            .await?;
        Ok(count)
    }

    /// Register the selected tree and publish its complete listing in one transaction.
    pub async fn publish_android_tree_inventory(
        &self,
        tree: &DocumentTree<'_>,
        display_name: Option<&str>,
        staging_directory: &Path,
        files: impl IntoIterator<Item = Result<AndroidInventoryFile>>,
    ) -> Result<String> {
        let (root_id, _) = self
            .publish_tree_listing(
                InventoryRoot::Tree {
                    address: tree,
                    display_name,
                },
                staging_directory,
                files,
            )
            .await?;
        Ok(root_id)
    }

    async fn publish_tree_listing(
        &self,
        root: InventoryRoot<'_>,
        staging_directory: &Path,
        files: impl IntoIterator<Item = Result<AndroidInventoryFile>>,
    ) -> Result<(String, u64)> {
        let _lock = try_claim_scan(&self.database_path)?.ok_or(Error::ScanInProgress)?;
        let cache = stage_path(&self.database_path, staging_directory);
        clear_abandoned_stage(&cache)?;
        let stage =
            tempfile::NamedTempFile::new_in(&cache).map_err(|error| file_error(&cache, error))?;
        let stage_path = stage
            .path()
            .to_str()
            .ok_or_else(|| Error::UnsupportedPath(stage.path().to_owned()))?;
        let mut connection = self.pool.acquire().await?;
        connection.close_on_drop();
        sqlx::query("ATTACH DATABASE ? AS android_inventory_stage")
            .bind(stage_path)
            .execute(&mut *connection)
            .await?;
        let published = publish_staged(&mut connection, root, files).await;
        // Close before removing the stage. Preserve the publication outcome.
        let _ = connection.close().await;
        published
    }
}

fn stage_path(database: &Path, cache: &Path) -> PathBuf {
    let workspace = hex::encode(Sha256::digest(database.as_os_str().as_encoded_bytes()));
    cache.join(format!("android-inventory-{workspace}"))
}

fn clear_abandoned_stage(cache: &Path) -> Result<()> {
    match fs::symlink_metadata(cache) {
        Ok(metadata) if metadata.is_dir() => {
            fs::remove_dir_all(cache).map_err(|error| file_error(cache, error))?;
        }
        Ok(_) => {
            return Err(Error::InvalidStoredValue(
                "Android inventory staging is not a directory".into(),
            ));
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => (),
        Err(error) => return Err(file_error(cache, error)),
    }
    fs::create_dir(cache).map_err(|error| file_error(cache, error))
}

async fn publish_staged(
    connection: &mut SqliteConnection,
    root: InventoryRoot<'_>,
    files: impl IntoIterator<Item = Result<AndroidInventoryFile>>,
) -> Result<(String, u64)> {
    let mut transaction = connection.begin().await?;
    // Keep unpublished rows in app-private cache. SQLite's default
    // temporary directory need not be writable in the Android sandbox.
    sqlx::query(
        "CREATE TABLE android_inventory_stage.files (
                document_id BLOB PRIMARY KEY NOT NULL,
                display_name TEXT NOT NULL CHECK (length(display_name) > 0),
                declared_size INTEGER
            ) STRICT, WITHOUT ROWID",
    )
    .execute(&mut *transaction)
    .await?;
    for file in files {
        let file = file?;
        let document_id = provider_document_key(&file.document_id)?;
        let declared_size = file
            .declared_size
            .map(i64::try_from)
            .transpose()
            .map_err(|_| {
                Error::InvalidStoredValue("Declared Android file size exceeds SQLite range".into())
            })?;
        let result = sqlx::query(
                "INSERT INTO android_inventory_stage.files (document_id, display_name, declared_size)
                 VALUES (?, ?, ?)
                 ON CONFLICT(document_id) DO UPDATE SET display_name = excluded.display_name
                 WHERE display_name = excluded.display_name AND declared_size IS excluded.declared_size",
            )
            .bind(document_id)
            .bind(file.display_name)
            .bind(declared_size)
            .execute(&mut *transaction)
            .await?;
        if result.rows_affected() == 0 {
            return Err(Error::InvalidStoredValue(
                "Android provider reported conflicting metadata for the same file".into(),
            ));
        }
    }

    let root_id = match root {
        InventoryRoot::Registered(id) => id.to_owned(),
        InventoryRoot::Tree {
            address,
            display_name,
        } => upsert_android_tree(&mut *transaction, address, display_name).await?,
    };
    let completed_at = jobs::now();
    let root = sqlx::query!(
        "UPDATE library_roots SET last_scanned_at = ?
             WHERE id = ? AND storage_kind = 'android_document_tree'",
        completed_at,
        root_id.as_str(),
    )
    .execute(&mut *transaction)
    .await?;
    if root.rows_affected() == 0 {
        return Err(Error::RootNotFound(root_id));
    }
    sqlx::query!(
        "DELETE FROM android_inventory_files WHERE root_id = ?",
        root_id
    )
    .execute(&mut *transaction)
    .await?;
    let inserted = sqlx::query(
        "INSERT INTO android_inventory_files (root_id, document_id, display_name, declared_size)
             SELECT ?, document_id, display_name, declared_size FROM android_inventory_stage.files",
    )
    .bind(&root_id)
    .execute(&mut *transaction)
    .await?
    .rows_affected();
    inventory::advance_revision(&mut transaction).await?;
    transaction.commit().await?;
    Ok((root_id, inserted))
}

impl Library {
    /// Browse the last complete provider listing, even if access is now unavailable.
    pub async fn android_inventory_page(
        &self,
        root_id: &str,
        page_size: u16,
        cursor: Option<&str>,
    ) -> Result<AndroidInventoryPage> {
        if !(1..=inventory::MAX_PAGE_SIZE).contains(&page_size) {
            return Err(Error::InvalidLibraryPage(
                "Android inventory page size is out of range",
            ));
        }
        let mut read = self.pool.begin().await?;
        let revision = inventory::published_revision(&mut read).await?;
        let completed_at = sqlx::query_scalar!(
            "SELECT last_scanned_at FROM library_roots
             WHERE id = ? AND storage_kind = 'android_document_tree'",
            root_id,
        )
        .fetch_optional(&mut *read)
        .await?
        .ok_or_else(|| Error::RootNotFound(root_id.into()))?;
        let (display_name, document_id) = match cursor {
            Some(encoded) => {
                let cursor: Cursor = serde_json::from_str(encoded).map_err(|_| {
                    Error::InvalidLibraryPage("The Android inventory cursor is invalid")
                })?;
                if cursor.root_id != root_id {
                    return Err(Error::InvalidLibraryPage(
                        "The Android inventory cursor belongs to a different folder",
                    ));
                }
                if cursor.revision != revision {
                    return Err(Error::LibraryChanged);
                }
                (cursor.display_name, cursor.document_id)
            }
            None => (String::new(), Vec::new()),
        };
        let limit = i64::from(page_size) + 1;
        let mut rows = sqlx::query!(
            "SELECT document_id, display_name, declared_size FROM android_inventory_files
             WHERE root_id = ? AND (display_name, document_id) > (?, ?)
             ORDER BY display_name, document_id LIMIT ?",
            root_id,
            display_name,
            document_id,
            limit,
        )
        .fetch_all(&mut *read)
        .await?;
        read.commit().await?;

        let next_cursor = if rows.len() > usize::from(page_size) {
            rows.pop();
            rows.last()
                .map(|row| {
                    serde_json::to_string(&Cursor {
                        root_id: root_id.into(),
                        revision,
                        display_name: row.display_name.clone(),
                        document_id: row.document_id.clone(),
                    })
                })
                .transpose()?
        } else {
            None
        };
        let files = rows
            .into_iter()
            .map(|row| {
                let (units, remainder) = row.document_id.as_chunks::<2>();
                if !remainder.is_empty() {
                    return Err(Error::InvalidStoredValue(
                        "Incomplete Android document ID".into(),
                    ));
                }
                Ok(AndroidInventoryFile {
                    document_id: units.iter().copied().map(u16::from_le_bytes).collect(),
                    display_name: row.display_name,
                    declared_size: row.declared_size.map(u64::try_from).transpose().map_err(
                        |_| Error::InvalidStoredValue("Negative declared Android file size".into()),
                    )?,
                })
            })
            .collect::<Result<_>>()?;
        Ok(AndroidInventoryPage {
            revision: revision.to_string(),
            completed_at,
            files,
            next_cursor,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: u16, name: &str, size: Option<u64>) -> AndroidInventoryFile {
        AndroidInventoryFile {
            document_id: vec![id],
            display_name: name.into(),
            declared_size: size,
        }
    }

    #[tokio::test]
    async fn interrupted_android_pick_leaves_no_root_or_renamed_listing() {
        let directory = tempfile::tempdir().unwrap();
        let database = directory.path().join("provider.sqlite3");
        let library = Library::open(&database).await.unwrap();
        let first = DocumentTree::new("android.test.provider", &[1]).unwrap();
        let second = DocumentTree::new("android.test.provider", &[2]).unwrap();
        let saved_file = entry(0x41, "Saved.nes", Some(256));
        let root = library
            .publish_android_tree_inventory(
                &first,
                Some("Saved folder"),
                directory.path(),
                [Ok(entry(0x41, "Saved.nes", Some(256)))],
            )
            .await
            .unwrap();
        let page = library
            .android_inventory_page(&root, 1, None)
            .await
            .unwrap();
        for tree in [&first, &second] {
            assert!(matches!(
                library
                    .publish_android_tree_inventory(
                        tree,
                        Some("Unpublished folder"),
                        directory.path(),
                        [
                            Ok(entry(0x42, "Unpublished.nes", None)),
                            Err(Error::InvalidStoredValue("Provider read canceled".into())),
                        ],
                    )
                    .await,
                Err(Error::InvalidStoredValue(_)),
            ));
        }
        drop(library);

        let library = Library::open(&database).await.unwrap();
        let folders = library.android_inventory_folders().await.unwrap();
        assert_eq!(folders.len(), 1);
        assert_eq!(folders[0].id, root);
        assert_eq!(folders[0].display_name.as_deref(), Some("Saved folder"));
        let saved = library
            .android_inventory_page(&root, 1, None)
            .await
            .unwrap();
        assert_eq!(saved.revision, page.revision);
        assert_eq!(saved.files, vec![saved_file]);
        assert_eq!(
            library
                .publish_android_tree_inventory(&first, None, directory.path(), [])
                .await
                .unwrap(),
            root
        );
    }

    #[tokio::test]
    async fn only_complete_android_listings_replace_the_published_page() {
        let directory = tempfile::tempdir().unwrap();
        let database = directory.path().join("provider.sqlite3");
        let library = Library::open(&database).await.unwrap();
        let tree = DocumentTree::new("android.test.provider", &[1]).unwrap();
        let root = library.register_android_tree(&tree, None).await.unwrap();
        let unopened = library
            .android_inventory_page(&root, 2, None)
            .await
            .unwrap();
        assert!(unopened.completed_at.is_none());
        assert!(unopened.files.is_empty());

        library
            .publish_android_inventory(
                &root,
                directory.path(),
                [
                    Ok(entry(0x41, "Atlas.nes", None)),
                    Ok(entry(0xD841, "Atlas.nes", Some(16384))),
                    Ok(entry(0x42, "beacon.sfc", Some(256))),
                ],
            )
            .await
            .unwrap();
        let first = library
            .android_inventory_page(&root, 1, None)
            .await
            .unwrap();
        assert!(first.completed_at.is_some());
        assert_eq!(first.files, vec![entry(0x41, "Atlas.nes", None)]);
        let cursor = first.next_cursor.as_deref().unwrap();
        assert_eq!(
            library
                .android_inventory_page(&root, 2, Some(cursor))
                .await
                .unwrap()
                .files,
            vec![
                entry(0xD841, "Atlas.nes", Some(16384)),
                entry(0x42, "beacon.sfc", Some(256))
            ],
        );

        let failure = library
            .publish_android_inventory(
                &root,
                directory.path(),
                [
                    Ok(entry(0x43, "unpublished.nes", None)),
                    Err(Error::InvalidStoredValue("Provider did not finish".into())),
                ],
            )
            .await
            .unwrap_err();
        assert!(matches!(failure, Error::InvalidStoredValue(_)));
        drop(library);

        let library = Library::open(&database).await.unwrap();
        let recovered = library
            .android_inventory_page(&root, 1, None)
            .await
            .unwrap();
        assert_eq!(recovered.revision, first.revision);
        assert_eq!(recovered.files, first.files);
        let staging = stage_path(library.database_path(), directory.path());
        let abandoned = staging.join("interrupted.sqlite");
        let journal = staging.join("interrupted.sqlite-journal");
        fs::write(&abandoned, b"unpublished metadata").unwrap();
        fs::write(&journal, b"unpublished journal").unwrap();
        let new = library
            .publish_android_inventory(
                &root,
                directory.path(),
                [
                    Ok(entry(0x42, "Beacon.sfc", Some(256))),
                    Ok(entry(0x42, "Beacon.sfc", Some(256))),
                ],
            )
            .await
            .unwrap();
        assert_eq!(new, 1);
        assert!(!abandoned.exists());
        assert!(!journal.exists());
        assert!(matches!(
            library.android_inventory_page(&root, 2, Some(cursor)).await,
            Err(Error::LibraryChanged),
        ));
        let complete = library
            .android_inventory_page(&root, 2, None)
            .await
            .unwrap();
        assert_eq!(complete.files, vec![entry(0x42, "Beacon.sfc", Some(256))]);
        assert!(complete.next_cursor.is_none());
    }
}
