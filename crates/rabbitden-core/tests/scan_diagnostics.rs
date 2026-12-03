#[cfg(unix)]
use rabbitden_core::ScanIssueCode;
use rabbitden_core::{Error, ErrorCode, Library, ScanIssuePageRequest, ScanJobState};
use serde_json::json;
use std::{fs, path::Path};

fn issue_request(job_id: &str, page_size: u16, cursor: Option<String>) -> ScanIssuePageRequest {
    ScanIssuePageRequest {
        job_id: job_id.into(),
        page_size,
        cursor,
    }
}

#[cfg(unix)]
#[tokio::test]
async fn many_diagnostics_are_persisted_and_paged_without_losing_equal_display_paths() {
    use rabbitden_core::Availability;
    use std::{collections::BTreeMap, ffi::OsString, os::unix::ffi::OsStringExt};

    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("files");
    fs::create_dir(&root).unwrap();
    let root = fs::canonicalize(root).unwrap();
    let database = temp.path().join("library.sqlite3");
    let library = Library::open(&database).await.unwrap();
    let original = root.join("previous.bin");
    fs::write(&original, b"previous source bytes").unwrap();
    let first_scan = library.scan(&root).await.unwrap();
    let previous = library.snapshot().await.unwrap().entries.remove(0);
    let retained = temp.path().join("retained.bin");
    fs::rename(&original, &retained).unwrap();
    fs::write(root.join("new.bin"), b"new source bytes").unwrap();

    // Each pair has a distinct filesystem identity but the same lossy display
    // path. A cursor based on display path would silently skip observations.
    let mut expected = BTreeMap::new();
    let mut source_paths = Vec::new();
    for index in 0..151 {
        for invalid_byte in [0xfe, 0xff] {
            let mut name = format!("unrepresentable-{index:03}-").into_bytes();
            name.push(invalid_byte);
            let path = root.join(OsString::from_vec(name));
            fs::write(&path, b"diagnostic source bytes").unwrap();
            *expected
                .entry(path.to_string_lossy().into_owned())
                .or_insert(0) += 1;
            source_paths.push(path);
        }
    }

    let report = library.scan(&root).await.unwrap();
    assert!(!report.complete);
    assert_eq!(report.issue_count, 302);
    assert_eq!(report.failed_files, 302);
    assert_eq!(report.files_scanned, 1);
    assert_eq!(report.files_added, 1);
    assert_eq!(report.files_missing, 0);
    let report_value = serde_json::to_value(&report).unwrap();
    assert!(report_value.get("issues").is_none());

    let first_page = library
        .scan_issues(issue_request(&report.job_id, 37, None))
        .await
        .unwrap();
    assert_eq!(first_page.job_id, report.job_id);
    assert_eq!(first_page.issues.len(), 37);
    let first_cursor = first_page.next_cursor.clone().unwrap();
    let first_page_value = serde_json::to_value(&first_page).unwrap();
    let mut page = first_page;
    let mut observed = BTreeMap::new();
    let mut total = 0;
    loop {
        assert!(page.issues.len() <= 37);
        for issue in page.issues {
            assert_eq!(issue.code, ScanIssueCode::UnsupportedPath);
            assert!(!issue.message.is_empty());
            *observed.entry(issue.path).or_insert(0) += 1;
            total += 1;
        }
        let Some(cursor) = page.next_cursor else {
            break;
        };
        assert!(total < report.issue_count);
        page = library
            .scan_issues(issue_request(&report.job_id, 37, Some(cursor)))
            .await
            .unwrap();
    }
    assert_eq!(total, report.issue_count);
    assert_eq!(observed, expected);

    for request in [
        issue_request(&first_scan.job_id, 37, Some(first_cursor)),
        issue_request(&report.job_id, 37, Some("invalid cursor".into())),
        issue_request(&report.job_id, 0, None),
        issue_request(&report.job_id, 201, None),
    ] {
        assert_eq!(
            library.scan_issues(request).await.unwrap_err().code(),
            ErrorCode::InvalidScanIssuePage,
        );
    }
    assert_eq!(
        library
            .scan_issues(issue_request("missing-job", 37, None))
            .await
            .unwrap_err()
            .code(),
        ErrorCode::ScanJobNotFound,
    );

    let reopened = Library::open(&database).await.unwrap();
    let overview = reopened.library_overview().await.unwrap();
    assert_eq!(overview.counts.files, 2);
    assert_eq!(overview.counts.present, 2);
    assert_eq!(overview.counts.missing, 0);
    assert_eq!(
        serde_json::to_value(overview.last_scan.unwrap()).unwrap(),
        report_value,
    );
    assert_eq!(
        serde_json::to_value(
            reopened
                .scan_issues(issue_request(&report.job_id, 37, None))
                .await
                .unwrap()
        )
        .unwrap(),
        first_page_value,
    );
    let snapshot = reopened.snapshot().await.unwrap();
    let preserved = snapshot
        .entries
        .iter()
        .find(|entry| entry.id == previous.id)
        .unwrap();
    assert_eq!(preserved.availability, Availability::Present);
    assert_eq!(preserved.sha256, previous.sha256);
    assert_eq!(preserved.scanned_at, previous.scanned_at);
    assert_eq!(fs::read(retained).unwrap(), b"previous source bytes");
    assert_eq!(fs::read(root.join("new.bin")).unwrap(), b"new source bytes");
    for path in source_paths {
        assert_eq!(fs::read(path).unwrap(), b"diagnostic source bytes");
    }
}

#[cfg(unix)]
#[tokio::test]
async fn failed_rebind_retains_diagnostics_without_publishing_its_files() {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};

    let temp = tempfile::tempdir().unwrap();
    let original = temp.path().join("original");
    let replacement = temp.path().join("replacement");
    fs::create_dir(&original).unwrap();
    fs::create_dir(&replacement).unwrap();
    let replacement = fs::canonicalize(replacement).unwrap();
    fs::write(original.join("keep.bin"), b"original bytes").unwrap();
    fs::write(replacement.join("new.bin"), b"replacement bytes").unwrap();
    let unsupported = replacement.join(OsStr::from_bytes(b"unrepresentable-\xff"));
    fs::write(&unsupported, b"unrepresentable bytes").unwrap();
    let database = temp.path().join("library.sqlite3");
    let library = Library::open(&database).await.unwrap();
    let report = library.scan(&original).await.unwrap();
    let before = serde_json::to_value(library.snapshot().await.unwrap()).unwrap();

    assert_eq!(
        library
            .rebind_root(&report.root_id, &replacement)
            .await
            .unwrap_err()
            .code(),
        ErrorCode::RebindIncomplete,
    );
    let reopened = Library::open(&database).await.unwrap();
    let failed = reopened.scan_activity().await.unwrap().latest.unwrap();
    assert_eq!(failed.state, ScanJobState::Failed);
    assert_eq!(failed.error_code, Some(ErrorCode::RebindIncomplete));
    let detail = reopened
        .scan_issues(issue_request(&failed.id, 10, None))
        .await
        .unwrap();
    assert_eq!(detail.issues.len(), 1);
    assert_eq!(detail.issues[0].code, ScanIssueCode::UnsupportedPath);
    assert_eq!(detail.issues[0].path, unsupported.to_string_lossy());
    assert!(detail.next_cursor.is_none());
    assert_eq!(
        serde_json::to_value(reopened.snapshot().await.unwrap()).unwrap(),
        before,
    );
    assert_eq!(
        fs::read(original.join("keep.bin")).unwrap(),
        b"original bytes"
    );
    assert_eq!(
        fs::read(replacement.join("new.bin")).unwrap(),
        b"replacement bytes"
    );
    assert_eq!(fs::read(unsupported).unwrap(), b"unrepresentable bytes");
}

#[tokio::test]
async fn upgrade_preserves_embedded_diagnostics_and_history_predating_jobs() {
    use sqlx::{SqlitePool, migrate::Migrator, sqlite::SqliteConnectOptions};

    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("files");
    fs::create_dir(&root).unwrap();
    let root = fs::canonicalize(root).unwrap();
    let root_path = root.to_str().unwrap();
    let source = root.join("retained.bin");
    fs::write(&source, b"abc").unwrap();
    let database = temp.path().join("library.sqlite3");
    let old_migrations = temp.path().join("old-migrations");
    fs::create_dir(&old_migrations).unwrap();
    for name in [
        "0001_local_inventory.sql",
        "0002_scan_jobs.sql",
        "0003_scan_staged_files.sql",
        "0004_library_page_indexes.sql",
    ] {
        fs::copy(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("migrations")
                .join(name),
            old_migrations.join(name),
        )
        .unwrap();
    }
    let pool = SqlitePool::connect_with(
        SqliteConnectOptions::new()
            .filename(&database)
            .create_if_missing(true)
            .foreign_keys(true),
    )
    .await
    .unwrap();
    Migrator::new(old_migrations.as_path())
        .await
        .unwrap()
        .run(&pool)
        .await
        .unwrap();
    let at = "2026-01-01T00:00:00.000000000Z";
    sqlx::query("INSERT INTO library_roots (id, path, added_at, last_scanned_at) VALUES ('retained-root', ?, ?, ?)")
        .bind(root_path)
        .bind(at)
        .bind(at)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO library_entries (id, root_id, path, relative_path, file_name, size_bytes, sha256, availability, first_seen_at, scanned_at, seen_in_scan) VALUES ('retained-entry', 'retained-root', ?, 'retained.bin', 'retained.bin', 3, 'ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad', 'present', ?, ?, '42')")
        .bind(source.to_str().unwrap())
        .bind(at)
        .bind(at)
        .execute(&pool)
        .await
        .unwrap();
    let legacy_issues = json!([
        {"path": "same-display-path", "code": "entry_unreadable", "message": "earlier directory error"},
        {"path": "same-display-path", "code": "unsupported_path", "message": "earlier path error"}
    ]);
    let recent_issues = json!([
        {"path": "later-file", "code": "file_changed", "message": "recent change error"},
        {"path": "later-directory", "code": "entry_unreadable", "message": "recent directory error"}
    ]);
    for (id, issues) in [(41_i64, &legacy_issues), (42, &recent_issues)] {
        let old_report = json!({
            "rootId": "retained-root",
            "rootPath": root_path,
            "startedAt": at,
            "completedAt": at,
            "filesScanned": 1,
            "filesAdded": 0,
            "filesUpdated": 0,
            "filesUnchanged": 1,
            "filesMissing": 0,
            "symlinksSkipped": 0,
            "failedFiles": 2,
            "complete": false,
            "issues": issues,
        });
        sqlx::query("INSERT INTO scan_history (id, root_id, completed_at, report_json) VALUES (?, 'retained-root', ?, ?)")
            .bind(id)
            .bind(at)
            .bind(old_report.to_string())
            .execute(&pool)
            .await
            .unwrap();
    }
    sqlx::query("INSERT INTO scan_jobs (id, root_path, state, files_examined, started_at, updated_at, scan_id) VALUES ('retained-job', ?, 'completed', 3, ?, ?, 42)")
        .bind(root_path)
        .bind(at)
        .bind(at)
        .execute(&pool)
        .await
        .unwrap();
    pool.close().await;

    let library = Library::open(&database).await.unwrap();
    let snapshot = library.snapshot().await.unwrap();
    assert_eq!(snapshot.roots.len(), 1);
    assert_eq!(snapshot.roots[0].id, "retained-root");
    assert_eq!(snapshot.entries.len(), 1);
    assert_eq!(snapshot.entries[0].id, "retained-entry");
    assert_eq!(snapshot.entries[0].first_seen_at, at);
    let report = snapshot.last_scan.unwrap();
    assert_eq!(report.job_id, "retained-job");
    assert_eq!(report.issue_count, 2);
    assert_eq!(report.failed_files, 2);
    assert!(!report.complete);
    let jobs = library
        .scan_job_page(rabbitden_core::ScanJobPageRequest {
            page_size: 10,
            cursor: None,
        })
        .await
        .unwrap()
        .jobs;
    assert_eq!(jobs.len(), 2);
    assert_eq!(jobs[0].id, "retained-job");
    let legacy_job = jobs.iter().find(|job| job.id != "retained-job").unwrap();
    assert_eq!(legacy_job.state, ScanJobState::Completed);
    // The directory traversal error is retained evidence, not an examined file.
    assert_eq!(legacy_job.files_examined, 2);
    let recorded_job = jobs.iter().find(|job| job.id == "retained-job").unwrap();
    assert_eq!(recorded_job.files_examined, 3);
    for (job_id, expected) in [
        (legacy_job.id.as_str(), legacy_issues),
        ("retained-job", recent_issues),
    ] {
        let first = library
            .scan_issues(issue_request(job_id, 1, None))
            .await
            .unwrap();
        let second = library
            .scan_issues(issue_request(job_id, 1, first.next_cursor))
            .await
            .unwrap();
        assert!(second.next_cursor.is_none());
        assert_eq!(
            serde_json::to_value([&first.issues[0], &second.issues[0]]).unwrap(),
            expected,
        );
    }
    assert_eq!(fs::read(source).unwrap(), b"abc");
    let pool = SqlitePool::connect_with(SqliteConnectOptions::new().filename(&database))
        .await
        .unwrap();
    let history: Vec<(i64, String)> =
        sqlx::query_as("SELECT id, report_json FROM scan_history ORDER BY id")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(history.len(), 2);
    assert_eq!(history[0].0, 41);
    assert_eq!(history[1].0, 42);
    for (_, stored_report) in history {
        let value: serde_json::Value = serde_json::from_str(&stored_report).unwrap();
        assert!(value.get("issues").is_none());
        assert_eq!(value["issueCount"], 2);
        assert!(value["jobId"].is_string());
    }
}

#[tokio::test]
async fn publication_and_failure_recording_errors_both_survive() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("files");
    fs::create_dir(&root).unwrap();
    fs::write(root.join("source.bin"), b"preserved source").unwrap();
    let database = temp.path().join("library.sqlite3");
    let library = Library::open(&database).await.unwrap();
    let before = serde_json::to_value(library.snapshot().await.unwrap()).unwrap();
    let pool = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(&database),
    )
    .await
    .unwrap();
    // Reject the real failure-recording update after the real publication has
    // failed to find its logical root. No mock result replaces either boundary.
    sqlx::query("CREATE TRIGGER reject_failure_record BEFORE UPDATE OF state ON scan_jobs WHEN NEW.state = 'failed' BEGIN SELECT RAISE(ABORT, 'fixture failure recording'); END")
        .execute(&pool)
        .await
        .unwrap();
    let error = library
        .rebind_root("missing-root", &root)
        .await
        .unwrap_err();
    assert_eq!(error.code(), ErrorCode::RootNotFound);
    let message = error.to_string();
    assert!(message.contains("missing-root"));
    assert!(message.contains("fixture failure recording"));
    match error {
        Error::ScanFailureRecording {
            original,
            recording,
        } => {
            assert!(matches!(*original, Error::RootNotFound(ref id) if id == "missing-root"));
            assert_eq!(recording.code(), ErrorCode::DatabaseError);
        }
        other => panic!("expected both failures, got {other:?}"),
    }
    assert_eq!(
        serde_json::to_value(library.snapshot().await.unwrap()).unwrap(),
        before
    );
    assert_eq!(
        fs::read(root.join("source.bin")).unwrap(),
        b"preserved source"
    );
    sqlx::query("DROP TRIGGER reject_failure_record")
        .execute(&pool)
        .await
        .unwrap();
    // Failure recording rolled back. Recovery still recognizes the abandoned
    // job and clears its successful staged files without publishing them.
    assert_eq!(
        library.scan_activity().await.unwrap().latest.unwrap().state,
        ScanJobState::Interrupted
    );
    let staged: i64 = sqlx::query_scalar("SELECT count(*) FROM scan_staged_files")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(staged, 0);
}
