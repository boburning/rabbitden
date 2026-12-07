use crate::{
    Capabilities, Channel, Error, ErrorCode, LibraryCounts, LibraryLocation, Result,
    backup::{StagedOutput, available_destination, file_error},
    capabilities,
    channel::DATABASE,
    schema::{BACKUP_APPLICATION_ID, application_id, open_read_only, reject_backup_marker},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::SqliteConnection;
use std::{
    fs,
    io::{self, Write},
    path::Path,
};

/// Only explicitly selected groups appear in a shared report.
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticSelection {
    pub runtime: bool,
    pub inventory: bool,
    pub scan_jobs: bool,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticPreview {
    pub report: DiagnosticReport,
    pub fingerprint: String,
}

impl DiagnosticPreview {
    /// The exact UTF-8 contents used for the fingerprint and local export.
    pub fn contents(&self) -> Result<String> {
        report_json(&self.report)
    }
}

// This export has a fixed set of fields. Do not put raw errors, environment
// values, file names, paths, credentials, or report text into this model.
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticReport {
    pub format_version: u8,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub runtime: Option<DiagnosticRuntime>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub inventory: Option<DiagnosticInventory>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub scan_jobs: Option<DiagnosticScanJobs>,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticRuntime {
    pub version: String,
    pub operating_system: String,
    pub architecture: String,
    pub channel: Option<Channel>,
    pub capabilities: Capabilities,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticInventory {
    pub workspace_available: bool,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub workspace_error: Option<ErrorCode>,
    #[cfg_attr(feature = "bindings", specta(type = u32))]
    pub roots: u64,
    pub counts: LibraryCounts,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticScanJobs {
    pub workspace_available: bool,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub workspace_error: Option<ErrorCode>,
    #[cfg_attr(feature = "bindings", specta(type = u32))]
    pub running: u64,
    #[cfg_attr(feature = "bindings", specta(type = u32))]
    pub completed: u64,
    #[cfg_attr(feature = "bindings", specta(type = u32))]
    pub cancelled: u64,
    #[cfg_attr(feature = "bindings", specta(type = u32))]
    pub interrupted: u64,
    #[cfg_attr(feature = "bindings", specta(type = u32))]
    pub failed: u64,
}

impl LibraryLocation {
    /// Read a diagnostic report from public build facts and selected counts.
    pub async fn preview_diagnostics(
        &self,
        selection: DiagnosticSelection,
    ) -> Result<DiagnosticPreview> {
        let channel = match self {
            Self::Channel(channel) => Some(*channel),
            Self::Explicit(_) => None,
        };
        let mut report = DiagnosticReport {
            format_version: 1,
            runtime: selection.runtime.then(|| DiagnosticRuntime {
                version: env!("CARGO_PKG_VERSION").into(),
                operating_system: std::env::consts::OS.into(),
                architecture: std::env::consts::ARCH.into(),
                channel,
                capabilities: capabilities(),
            }),
            inventory: selection.inventory.then(DiagnosticInventory::default),
            scan_jobs: selection.scan_jobs.then(DiagnosticScanJobs::default),
        };
        if selection.inventory || selection.scan_jobs {
            let database = match self {
                Self::Channel(channel) => channel.checked_database_path(),
                Self::Explicit(path) => Ok(path.to_path_buf()),
            };
            let result = match database {
                Ok(path) => populate_workspace(&path, &mut report).await,
                Err(error) => Err(error),
            };
            if let Err(error) = result {
                let code = error.code();
                if let Some(inventory) = &mut report.inventory {
                    *inventory = DiagnosticInventory {
                        workspace_error: Some(code),
                        ..Default::default()
                    };
                }
                if let Some(scan_jobs) = &mut report.scan_jobs {
                    *scan_jobs = DiagnosticScanJobs {
                        workspace_error: Some(code),
                        ..Default::default()
                    };
                }
            }
        }
        let fingerprint = hex::encode(Sha256::digest(report_json(&report)?.as_bytes()));
        Ok(DiagnosticPreview {
            report,
            fingerprint,
        })
    }

    /// Export exactly the reviewed content to a new local file.
    pub async fn export_diagnostics(
        &self,
        selection: DiagnosticSelection,
        reviewed_fingerprint: &str,
        output: impl AsRef<Path>,
    ) -> Result<DiagnosticPreview> {
        let preview = self.preview_diagnostics(selection).await?;
        if preview.fingerprint != reviewed_fingerprint {
            return Err(Error::DiagnosticPreviewChanged);
        }
        let output = available_destination(output.as_ref()).map_err(diagnostic_destination)?;
        if is_workspace_destination(self, &output)? {
            return Err(Error::DiagnosticDestinationInUse(output));
        }
        #[expect(
            clippy::expect_used,
            reason = "available_destination joins a filename onto an existing canonical directory"
        )]
        let parent = output.parent().expect("the output has an existing parent");
        let staging = StagedOutput::new(parent)?;
        staging
            .file()
            .write_all(preview.contents()?.as_bytes())
            .map_err(|error| file_error(staging.path(), error))?;
        staging.publish(&output).map_err(diagnostic_destination)?;
        Ok(preview)
    }
}

fn is_workspace_destination(location: &LibraryLocation, output: &Path) -> Result<bool> {
    #[expect(
        clippy::expect_used,
        reason = "The sole caller passes a filename validated by available_destination"
    )]
    let name = output.file_name().expect("the destination has a filename");
    if name
        .as_encoded_bytes()
        .eq_ignore_ascii_case(DATABASE.as_bytes())
    {
        return Ok(true);
    }
    let LibraryLocation::Explicit(database) = location else {
        return Ok(false);
    };
    let database = std::path::absolute(database).map_err(|error| file_error(database, error))?;
    let (Some(database_name), Some(database_parent), Some(output_parent)) =
        (database.file_name(), database.parent(), output.parent())
    else {
        return Ok(false);
    };
    if database_name.as_encoded_bytes() == DATABASE.as_bytes() && name.as_encoded_bytes().is_ascii()
    {
        return Ok(false);
    }
    match same_file::is_same_file(database_parent, output_parent) {
        // An existing database's aliases are found by the output lookup.
        // For an absent custom name, use a different directory so aliases
        // cannot be introduced by creating the export.
        Ok(true) => database
            .try_exists()
            .map(|exists| !exists)
            .map_err(|error| file_error(&database, error)),
        Ok(false) => Ok(false),
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
            ) =>
        {
            Ok(false)
        }
        Err(error) => Err(file_error(database_parent, error)),
    }
}

async fn populate_workspace(database: &Path, report: &mut DiagnosticReport) -> Result<()> {
    let path = match fs::canonicalize(database) {
        Ok(path) => path,
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
            ) =>
        {
            return Ok(());
        }
        Err(error) => return Err(file_error(database, error)),
    };
    reject_backup_marker(&path).await?;
    let pool = open_read_only(&path).await?;
    let mut settled = pool.begin().await?;
    if application_id(&mut settled).await? == BACKUP_APPLICATION_ID {
        return Err(Error::WorkspaceIsBackup(path));
    }
    if let Some(inventory) = &mut report.inventory {
        *inventory = count_inventory(&mut settled).await?;
    }
    if let Some(scan_jobs) = &mut report.scan_jobs {
        *scan_jobs = count_scan_jobs(&mut settled).await?;
    }
    settled.commit().await?;
    pool.close().await;
    Ok(())
}

async fn count_inventory(connection: &mut SqliteConnection) -> Result<DiagnosticInventory> {
    let row = sqlx::query!(
        r#"SELECT (SELECT count(*) FROM library_roots) AS "roots!: i64",
                  count(*) AS "files!: i64",
                  count(*) FILTER (WHERE availability = 'present') AS "present!: i64",
                  count(*) FILTER (WHERE availability = 'missing') AS "missing!: i64"
           FROM library_entries"#
    )
    .fetch_one(connection)
    .await?;
    Ok(DiagnosticInventory {
        workspace_available: true,
        workspace_error: None,
        roots: row.roots as u64,
        counts: LibraryCounts {
            files: row.files as u64,
            present: row.present as u64,
            missing: row.missing as u64,
        },
    })
}

async fn count_scan_jobs(connection: &mut SqliteConnection) -> Result<DiagnosticScanJobs> {
    let row = sqlx::query!(
        r#"SELECT count(*) FILTER (WHERE state = 'running') AS "running!: i64",
                  count(*) FILTER (WHERE state = 'completed') AS "completed!: i64",
                  count(*) FILTER (WHERE state = 'cancelled') AS "cancelled!: i64",
                  count(*) FILTER (WHERE state = 'interrupted') AS "interrupted!: i64",
                  count(*) FILTER (WHERE state = 'failed') AS "failed!: i64"
           FROM scan_jobs"#
    )
    .fetch_one(connection)
    .await?;
    Ok(DiagnosticScanJobs {
        workspace_available: true,
        workspace_error: None,
        running: row.running as u64,
        completed: row.completed as u64,
        cancelled: row.cancelled as u64,
        interrupted: row.interrupted as u64,
        failed: row.failed as u64,
    })
}

fn report_json(report: &DiagnosticReport) -> Result<String> {
    let mut output = serde_json::to_string_pretty(report)?;
    output.push('\n');
    Ok(output)
}

fn diagnostic_destination(error: Error) -> Error {
    match error {
        Error::BackupDestinationInUse(path) => Error::DiagnosticDestinationInUse(path),
        error => error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn export_reserves_an_explicit_database_before_it_exists() {
        let temp = tempfile::tempdir().unwrap();
        let selection = DiagnosticSelection {
            runtime: true,
            inventory: false,
            scan_jobs: false,
        };
        for (database, destination) in [
            ("custom.sqlite3", "CUSTOM.SQLITE3"),
            ("café.sqlite3", "cafe\u{301}.sqlite3"),
        ] {
            let location = LibraryLocation::Explicit(temp.path().join(database));
            let preview = location.preview_diagnostics(selection).await.unwrap();
            let destination = temp.path().join(destination);
            assert_eq!(
                location
                    .export_diagnostics(selection, &preview.fingerprint, &destination)
                    .await
                    .unwrap_err()
                    .code(),
                ErrorCode::DiagnosticDestinationInUse
            );
            assert!(!destination.exists());
        }
        let location = LibraryLocation::Explicit(temp.path().join(DATABASE));
        let preview = location.preview_diagnostics(selection).await.unwrap();
        let safe = temp.path().join("support.json");
        location
            .export_diagnostics(selection, &preview.fingerprint, &safe)
            .await
            .unwrap();
        assert!(safe.is_file());

        let reports = temp.path().join("reports");
        fs::create_dir(&reports).unwrap();
        let custom = LibraryLocation::Explicit(temp.path().join("café.sqlite3"));
        let preview = custom.preview_diagnostics(selection).await.unwrap();
        let safe = reports.join("rapport café.json");
        custom
            .export_diagnostics(selection, &preview.fingerprint, &safe)
            .await
            .unwrap();
        assert!(safe.is_file());
    }
}
