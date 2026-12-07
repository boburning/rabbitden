use super::{
    Destination, WorkspaceRestoreTarget, canonicalize, capture,
    comparison::{attached_inventory, attached_pending_copies, workspace_file_identity},
    path_text, verify_staged_rollback_header,
};
use crate::{
    Channel, Error, InventoryDifferenceCounts, Result, WorkspaceBackup,
    WorkspaceInventoryComparison, WorkspaceRestoreStatus,
    backup::{StagedOutput, connect, file_error, inspect_workspace_backup},
    paths::{
        has_workspace_sidecar_suffix, require_private_save_workspace,
        try_claim_ra_account_selection, try_claim_scan, workspace_files,
    },
    schema::{inspect_workspace, open_read_only},
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use sqlx::{AssertSqlSafe, SqliteConnection, sqlite::SqliteConnectOptions};
use std::{
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    io,
    path::Path,
    time::{Duration, SystemTime},
};

// Parent tables precede dependents. The publication revision stays monotonic on
// the occupied workspace rather than inheriting the incoming revision.
const CONTENT_TABLES: &[&str] = &[
    "library_roots",
    "library_entries",
    "last_retroarch_play",
    "prepared_copy_receipts",
    "save_snapshots",
    "practice_plans",
    "practice_attempts",
    "scan_history",
    "scan_jobs",
    "scan_staged_files",
    "scan_issues",
    "android_inventory_files",
    "provider_document_observations",
    "portable_copy_anchors",
    "ra_copy_hash_observations",
    "ra_provider_hash_observations",
    "ra_catalog_captures",
    "ra_system_roster",
    "ra_public_system_catalog",
    "ra_public_system_games",
    "ra_public_set_routes",
    "ra_catalog_hashes",
    "ra_game_index",
    "ra_game_index_hashes",
    "ra_supported_file_captures",
    "ra_supported_files",
    "ra_account_profiles",
    "ra_account_selection",
    "ra_game_set_captures",
    "ra_game_sets",
    "ra_account_subset_defaults",
    "ra_game_subset_choices",
    "ra_player_goals",
    "ra_working_on",
    "ra_working_on_notes",
    "ra_working_on_order_tokens",
    "ra_game_wrap_ups",
    "ra_library_game_membership",
    "ra_library_shelves",
    "ra_smart_library_shelves",
    "ra_library_shelf_games",
    "ra_game_checklist_adoptions",
    "ra_game_checklist_revisions",
    "ra_home_game_choice",
    "ra_account_game_progress",
    "ra_account_achievement_progress",
    "workspace_launch_mode",
    "game_launch_modes",
    "notification_profiles",
    "memories",
    "blind_mode",
    "studio_projects",
    "studio_plan_revisions",
];

#[derive(Clone, Copy)]
enum Operation {
    Replace,
    Undo,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceReplacementReview {
    pub incoming: WorkspaceBackup,
    pub preserved: WorkspaceBackup,
    pub database_path: String,
    pub destination_channel: Option<Channel>,
    pub inventory_comparison: WorkspaceInventoryComparison,
    pub pending_copy_comparison: InventoryDifferenceCounts,
    pub fingerprint: String,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceReplacementReceipt {
    pub database_path: String,
    pub preserved_backup: String,
    pub revision: String,
}

struct Archive {
    staged: StagedOutput,
    digest: [u8; 32],
    summary: WorkspaceBackup,
    original_stamp: (u64, u64, SystemTime),
}

impl Archive {
    async fn read(requested: &Path, destination: &Path) -> Result<Self> {
        const PATH_CONFLICT: &str =
            "Select backup files outside workspace database and sidecar paths";
        let source = canonicalize(requested)?;
        if source == destination || has_workspace_sidecar_suffix(&source) {
            return Err(unavailable(PATH_CONFLICT));
        }
        let source_identity = workspace_file_identity(&source)?;
        for companion in workspace_files(destination) {
            match workspace_file_identity(&companion) {
                Ok(identity) if identity == source_identity => {
                    return Err(unavailable(PATH_CONFLICT));
                }
                Ok(_) => (),
                Err(Error::Io { source, .. }) if source.kind() == io::ErrorKind::NotFound => (),
                Err(error) => return Err(error),
            }
        }
        let original_stamp = archive_stamp(&source)?;
        let (staged, digest) = capture(&source, std::env::temp_dir()).await?;
        verify_staged_rollback_header(staged.path())?;
        let mut summary = inspect_workspace_backup(staged.path()).await?;
        if summary.source_platform != std::env::consts::OS {
            return Err(unavailable(
                "Replacement requires backups made on this operating system",
            ));
        }
        summary.path = path_text(&source)?.into();
        Ok(Self {
            staged,
            digest,
            summary,
            original_stamp,
        })
    }

    fn verify_original(&self) -> Result<()> {
        if archive_stamp(Path::new(&self.summary.path))? != self.original_stamp {
            return Err(Error::WorkspaceRestoreChanged);
        }
        Ok(())
    }
}

fn archive_stamp(path: &Path) -> Result<(u64, u64, SystemTime)> {
    let metadata = fs::symlink_metadata(path).map_err(|error| file_error(path, error))?;
    if !metadata.is_file() {
        return Err(Error::WorkspaceRestoreChanged);
    }
    let mut identity = DefaultHasher::new();
    workspace_file_identity(path)?.hash(&mut identity);
    let modified = metadata
        .modified()
        .map_err(|error| file_error(path, error))?;
    Ok((identity.finish(), metadata.len(), modified))
}

/// Review a replacement only when the selected destination backup describes the occupied workspace.
pub async fn preview_workspace_replacement(
    incoming: impl AsRef<Path>,
    preserved: impl AsRef<Path>,
    target: WorkspaceRestoreTarget<'_>,
) -> Result<WorkspaceReplacementReview> {
    review(
        incoming.as_ref(),
        preserved.as_ref(),
        target,
        Operation::Replace,
    )
    .await
}

/// Review restoring the saved state from immediately before the last replacement.
pub async fn preview_workspace_replacement_undo(
    previous: impl AsRef<Path>,
    installed: impl AsRef<Path>,
    target: WorkspaceRestoreTarget<'_>,
) -> Result<WorkspaceReplacementReview> {
    review(
        previous.as_ref(),
        installed.as_ref(),
        target,
        Operation::Undo,
    )
    .await
}

async fn review(
    incoming: &Path,
    preserved: &Path,
    target: WorkspaceRestoreTarget<'_>,
    operation: Operation,
) -> Result<WorkspaceReplacementReview> {
    let destination = occupied_destination(target)?;
    let identity = workspace_file_identity(&destination.database)?;
    let incoming = Archive::read(incoming, &destination.database).await?;
    let preserved = Archive::read(preserved, &destination.database).await?;
    require_unlinked_files(&destination.database)?;
    let reader = open_read_only(&destination.database).await?;
    let result = async {
        let mut read = reader.begin().await?;
        attach_and_confirm(&mut read, &destination, &incoming, &preserved, operation).await?;
        Ok::<_, Error>((
            attached_inventory(&mut read).await?,
            attached_pending_copies(&mut read).await?,
        ))
    }
    .await;
    reader.close().await;
    let (inventory_comparison, pending_copy_comparison) = result?;
    destination.verify(target, false)?;
    require_unlinked_files(&destination.database)?;
    if workspace_file_identity(&destination.database)? != identity {
        return Err(Error::WorkspaceRestoreChanged);
    }
    preserved.verify_original()?;
    incoming.verify_original()?;
    let fingerprint = fingerprint(&destination, &identity, &incoming, &preserved, operation)?;
    Ok(WorkspaceReplacementReview {
        incoming: incoming.summary,
        preserved: preserved.summary,
        database_path: path_text(&destination.database)?.into(),
        destination_channel: destination.channel,
        inventory_comparison,
        pending_copy_comparison,
        fingerprint,
    })
}

/// Replace the contents of one occupied workspace in a SQLite transaction.
pub async fn replace_workspace(
    incoming: impl AsRef<Path>,
    preserved: impl AsRef<Path>,
    target: WorkspaceRestoreTarget<'_>,
    reviewed_fingerprint: &str,
) -> Result<WorkspaceReplacementReceipt> {
    apply(
        incoming.as_ref(),
        preserved.as_ref(),
        target,
        reviewed_fingerprint,
        Operation::Replace,
    )
    .await
}

/// Undo the latest replacement when its archives and installed state still match review.
pub async fn undo_workspace_replacement(
    previous: impl AsRef<Path>,
    installed: impl AsRef<Path>,
    target: WorkspaceRestoreTarget<'_>,
    reviewed_fingerprint: &str,
) -> Result<WorkspaceReplacementReceipt> {
    apply(
        previous.as_ref(),
        installed.as_ref(),
        target,
        reviewed_fingerprint,
        Operation::Undo,
    )
    .await
}

async fn apply(
    incoming: &Path,
    preserved: &Path,
    target: WorkspaceRestoreTarget<'_>,
    reviewed_fingerprint: &str,
    operation: Operation,
) -> Result<WorkspaceReplacementReceipt> {
    let destination = occupied_destination(target)?;
    let identity = workspace_file_identity(&destination.database)?;
    let incoming = Archive::read(incoming, &destination.database).await?;
    let preserved = Archive::read(preserved, &destination.database).await?;
    if fingerprint(&destination, &identity, &incoming, &preserved, operation)?
        != reviewed_fingerprint
    {
        return Err(Error::WorkspaceRestoreChanged);
    }
    let _scan_lock = try_claim_scan(&destination.database)?.ok_or(Error::ScanInProgress)?;
    let _selection_guard = try_claim_ra_account_selection(&destination.database)?;
    require_unlinked_files(&destination.database)?;
    let workspace = connect(
        SqliteConnectOptions::new()
            .filename(&destination.database)
            .busy_timeout(Duration::from_secs(30)),
    )
    .await?;
    let result = async {
        let mut write = workspace.begin_with("BEGIN IMMEDIATE").await?;
        attach_and_confirm(&mut write, &destination, &incoming, &preserved, operation).await?;
        let revision = replace_state(&mut write).await?;
        record_operation(&mut write, &incoming, &preserved, revision, operation).await?;
        destination.verify(target, false)?;
        require_unlinked_files(&destination.database)?;
        if workspace_file_identity(&destination.database)? != identity {
            return Err(Error::WorkspaceRestoreChanged);
        }
        preserved.verify_original()?;
        incoming.verify_original()?;
        write.commit().await?;
        Ok(WorkspaceReplacementReceipt {
            database_path: path_text(&destination.database)?.into(),
            preserved_backup: preserved.summary.path.clone(),
            revision: revision.to_string(),
        })
    }
    .await;
    workspace.close().await;
    result
}

fn occupied_destination(target: WorkspaceRestoreTarget<'_>) -> Result<Destination> {
    let destination = Destination::resolve(target)?;
    if destination.status()? != WorkspaceRestoreStatus::DestinationInUse
        || !fs::symlink_metadata(&destination.database).is_ok_and(|metadata| metadata.is_file())
    {
        return Err(unavailable(
            "Select an occupied workspace with a regular database file",
        ));
    }
    require_unlinked_files(&destination.database)?;
    Ok(destination)
}

fn require_unlinked_files(database: &Path) -> Result<()> {
    for path in workspace_files(database) {
        let metadata = match fs::symlink_metadata(&path) {
            Ok(metadata) => metadata,
            Err(error) if path != database && error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(file_error(&path, error)),
        };
        if !metadata.is_file() || !has_one_link(&path, &metadata)? {
            return Err(unavailable(
                "The workspace database or a sidecar is linked or is not a regular file",
            ));
        }
    }
    Ok(())
}

#[cfg(unix)]
fn has_one_link(_path: &Path, metadata: &fs::Metadata) -> Result<bool> {
    use std::os::unix::fs::MetadataExt;
    // A separate file descriptor could release existing POSIX SQLite locks.
    Ok(metadata.nlink() == 1)
}

#[cfg(windows)]
fn has_one_link(path: &Path, _metadata: &fs::Metadata) -> Result<bool> {
    use cap_fs_ext::MetadataExt;
    let metadata = crate::paths::open_no_follow(path)
        .and_then(|file| cap_std::fs::Metadata::from_file(&file))
        .map_err(|error| file_error(path, error))?;
    Ok(metadata.nlink() == 1)
}

fn fingerprint(
    destination: &Destination,
    identity: &impl Hash,
    incoming: &Archive,
    preserved: &Archive,
    operation: Operation,
) -> Result<String> {
    let mut file = DefaultHasher::new();
    identity.hash(&mut file);
    let mut digest = Sha256::new();
    let domain = match operation {
        Operation::Replace => b"rabbitden-workspace-replacement-v1\0".as_slice(),
        Operation::Undo => b"rabbitden-workspace-replacement-undo-v1\0".as_slice(),
    };
    digest.update(domain);
    digest.update(file.finish().to_be_bytes());
    digest.update(incoming.digest);
    digest.update(preserved.digest);
    for value in [
        path_text(&destination.database)?,
        destination.channel.map_or("directory", Channel::name),
        incoming.summary.path.as_str(),
        preserved.summary.path.as_str(),
    ] {
        digest.update((value.len() as u64).to_be_bytes());
        digest.update(value.as_bytes());
    }
    Ok(hex::encode(digest.finalize()))
}

async fn attach_and_confirm(
    connection: &mut SqliteConnection,
    destination: &Destination,
    incoming: &Archive,
    preserved: &Archive,
    operation: Operation,
) -> Result<()> {
    if !inspect_workspace(connection, &destination.database).await? {
        return Err(unavailable(
            "Open and update the destination before replacing it",
        ));
    }
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT name FROM main.sqlite_schema WHERE type = 'table'
         AND name NOT IN ('_sqlx_migrations', 'inventory_publication', 'workspace_replacement',
                          'sqlite_sequence', 'retroarch_play_order')",
    )
    .fetch_all(&mut *connection)
    .await?;
    if tables.len() != CONTENT_TABLES.len()
        || tables
            .iter()
            .any(|table| !CONTENT_TABLES.contains(&table.as_str()))
    {
        return Err(unavailable(
            "This build does not support replacing that workspace schema",
        ));
    }
    sqlx::query("ATTACH DATABASE ? AS preserved")
        .bind(path_text(preserved.staged.path())?)
        .execute(&mut *connection)
        .await?;
    sqlx::query("ATTACH DATABASE ? AS incoming")
        .bind(path_text(incoming.staged.path())?)
        .execute(&mut *connection)
        .await?;
    let contains_saves: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM incoming.save_snapshots)")
            .fetch_one(&mut *connection)
            .await?;
    if contains_saves {
        require_private_save_workspace(&destination.database)?;
    }
    let unfinished: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM incoming.scan_jobs WHERE state = 'running')
             OR EXISTS (SELECT 1 FROM incoming.scan_staged_files)
             OR EXISTS (SELECT 1 FROM preserved.scan_jobs WHERE state = 'running')
             OR EXISTS (SELECT 1 FROM preserved.scan_staged_files)",
    )
    .fetch_one(&mut *connection)
    .await?;
    if unfinished {
        return Err(unavailable(
            "A backup contains unfinished scans. Save a new workspace backup for replacement",
        ));
    }
    if matches!(operation, Operation::Undo) {
        let unchanged: bool = sqlx::query_scalar(
            "SELECT EXISTS (
                SELECT 1 FROM main.workspace_replacement r
                JOIN main.inventory_publication p ON p.id = r.id
                WHERE r.revision = p.revision
                  AND r.installed_digest = ? AND r.previous_digest = ?)",
        )
        .bind(&preserved.digest[..])
        .bind(&incoming.digest[..])
        .fetch_one(&mut *connection)
        .await?;
        if !unchanged {
            return Err(unavailable(
                "The backups or workspace revision do not match the latest replacement",
            ));
        }
    }
    let local_state: &[&str] = match operation {
        Operation::Replace => &[
            "inventory_publication",
            "workspace_replacement",
            "sqlite_sequence",
        ],
        Operation::Undo => &[],
    };
    for table in CONTENT_TABLES.iter().chain(local_state) {
        if !table_matches(connection, table).await? {
            return Err(unavailable(match operation {
                Operation::Replace => {
                    "The destination differs from its saved backup. Save a fresh backup before replacing it"
                }
                Operation::Undo => {
                    "The workspace changed after replacement. Restore the previous backup to a separate workspace"
                }
            }));
        }
    }
    Ok(())
}

async fn record_operation(
    connection: &mut SqliteConnection,
    incoming: &Archive,
    preserved: &Archive,
    revision: i64,
    operation: Operation,
) -> Result<()> {
    match operation {
        Operation::Replace => {
            sqlx::query(
                "INSERT INTO main.workspace_replacement (id, revision, installed_digest, previous_digest)
                 VALUES (1, ?, ?, ?)
                 ON CONFLICT (id) DO UPDATE SET revision = excluded.revision,
                   installed_digest = excluded.installed_digest, previous_digest = excluded.previous_digest",
            )
            .bind(revision)
            .bind(&incoming.digest[..])
            .bind(&preserved.digest[..])
            .execute(connection)
            .await?;
        }
        Operation::Undo => {
            sqlx::query("DELETE FROM main.workspace_replacement WHERE id = 1")
                .execute(connection)
                .await?;
        }
    }
    Ok(())
}

async fn table_matches(connection: &mut SqliteConnection, table: &str) -> Result<bool> {
    // The table names come from the supported schema above. Column names come
    // from that validated schema and are quoted as identifiers.
    let columns: Vec<String> = sqlx::query_scalar("SELECT name FROM pragma_table_info(?, 'main')")
        .bind(table)
        .fetch_all(&mut *connection)
        .await?;
    let equal = columns
        .iter()
        .map(|column| {
            let column = column.replace('"', "\"\"");
            format!("a.\"{column}\" IS b.\"{column}\"")
        })
        .collect::<Vec<_>>()
        .join(" AND ");
    let query = format!(
        "SELECT NOT EXISTS (
             SELECT 1 FROM main.{table} a
             WHERE NOT EXISTS (SELECT 1 FROM preserved.{table} b WHERE {equal})
         ) AND NOT EXISTS (
             SELECT 1 FROM preserved.{table} b
             WHERE NOT EXISTS (SELECT 1 FROM main.{table} a WHERE {equal})
         )"
    );
    Ok(sqlx::query_scalar(AssertSqlSafe(query))
        .fetch_one(connection)
        .await?)
}

async fn replace_state(connection: &mut SqliteConnection) -> Result<i64> {
    sqlx::query("PRAGMA defer_foreign_keys = ON")
        .execute(&mut *connection)
        .await?;
    for table in CONTENT_TABLES.iter().rev() {
        sqlx::query(AssertSqlSafe(format!("DELETE FROM main.{table}")))
            .execute(&mut *connection)
            .await?;
    }
    for table in CONTENT_TABLES {
        sqlx::query(AssertSqlSafe(format!(
            "INSERT INTO main.{table} SELECT * FROM incoming.{table}"
        )))
        .execute(&mut *connection)
        .await?;
    }
    sqlx::query(
        "UPDATE main.sqlite_sequence AS saved
         SET seq = max(saved.seq, coalesce((
             SELECT src.seq FROM incoming.sqlite_sequence src WHERE src.name = saved.name
         ), saved.seq))
         WHERE saved.name IN ('scan_history', 'scan_issues', 'save_snapshots', 'ra_working_on', 'ra_game_wrap_ups')",
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query(
        "INSERT INTO main.sqlite_sequence (name, seq)
         SELECT name, seq FROM incoming.sqlite_sequence src
         WHERE src.name IN ('scan_history', 'scan_issues', 'save_snapshots', 'ra_working_on', 'ra_game_wrap_ups')
           AND NOT EXISTS (SELECT 1 FROM main.sqlite_sequence saved WHERE saved.name = src.name)",
    )
    .execute(&mut *connection)
    .await?;
    // Keep launch order monotonic and fence sessions still open across the
    // replacement. Their reservations belong to the outgoing workspace state.
    sqlx::query(
        "UPDATE main.retroarch_play_order
         SET last_order = max(last_order, coalesce(
             (SELECT last_order FROM incoming.retroarch_play_order WHERE singleton = 1), last_order
         ))
         WHERE singleton = 1",
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query("UPDATE main.retroarch_play_order SET invalid_through_order = last_order WHERE singleton = 1")
        .execute(&mut *connection)
        .await?;
    Ok(sqlx::query_scalar(
        "UPDATE main.inventory_publication
         SET revision = max(revision, (SELECT revision FROM incoming.inventory_publication WHERE id = 1)) + 1,
             replacement_generation = replacement_generation + 1
         WHERE id = 1 RETURNING revision",
    ).fetch_one(connection).await?)
}

fn unavailable(message: &'static str) -> Error {
    Error::WorkspaceRestoreUnavailable(message)
}
