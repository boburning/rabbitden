use rabbitden_core::{
    AndroidInventoryFile, Availability, Compatibility, Error, ErrorCode, Library, LibraryLocation,
    LibraryPageRequest, NotificationChoiceSource, NotificationChoices, NotificationProfileChange,
    NotificationScope, NotificationSize, PlayMode, WorkspaceRestoreTarget,
    backup_restore_destination, fingerprint::fingerprint_reader, inspect_portable_library,
    inspect_workspace_backup, preview_workspace_replacement, preview_workspace_replacement_undo,
    preview_workspace_restore, replace_workspace, restore_workspace_backup, storage::DocumentTree,
    undo_workspace_replacement,
};
use sqlx::{Connection, SqliteConnection, sqlite::SqliteConnectOptions};
use std::{fs, num::NonZeroU32};
use tempfile::TempDir;

#[expect(
    clippy::unwrap_used,
    reason = "A failed fixture setup must fail its test"
)]
async fn setup() -> (TempDir, std::path::PathBuf, Library) {
    let temp = TempDir::new().unwrap();
    let games = temp.path().join("games");
    fs::create_dir(&games).unwrap();
    let library = Library::open(temp.path().join("state/library.sqlite3"))
        .await
        .unwrap();
    (temp, games, library)
}

#[tokio::test]
async fn launch_mode_overrides_keep_their_scope_and_survive_workspace_restore() {
    let (temp, _, library) = setup().await;
    let game = NonZeroU32::new(101);
    let other_game = NonZeroU32::new(102);
    assert_eq!(
        library
            .launch_mode_preference(game)
            .await
            .unwrap()
            .preferred_mode,
        None
    );

    library
        .save_launch_mode(None, Some(PlayMode::Hardcore))
        .await
        .unwrap();
    library
        .save_launch_mode(game, Some(PlayMode::Casual))
        .await
        .unwrap();
    let preference = library.launch_mode_preference(game).await.unwrap();
    assert_eq!(preference.workspace_default, Some(PlayMode::Hardcore));
    assert_eq!(preference.game_override, Some(PlayMode::Casual));
    assert_eq!(preference.preferred_mode, Some(PlayMode::Casual));
    let other = library.launch_mode_preference(other_game).await.unwrap();
    assert_eq!(other.game_override, None);
    assert_eq!(other.preferred_mode, Some(PlayMode::Hardcore));

    let location = LibraryLocation::Explicit(library.database_path().into());
    let backup = temp.path().join("mode-preferences.sqlite3");
    location.backup_workspace(&backup).await.unwrap();
    let dest = temp.path().join("restored");
    fs::create_dir(&dest).unwrap();
    let target = WorkspaceRestoreTarget::Directory(&dest);
    let review = preview_workspace_restore(&backup, target).await.unwrap();
    restore_workspace_backup(&backup, target, review.fingerprint.as_deref().unwrap())
        .await
        .unwrap();
    let restored = Library::open(dest.join("library.sqlite3")).await.unwrap();
    assert_eq!(
        restored.launch_mode_preference(game).await.unwrap(),
        preference
    );

    restored.save_launch_mode(None, None).await.unwrap();
    assert_eq!(
        restored
            .launch_mode_preference(game)
            .await
            .unwrap()
            .preferred_mode,
        Some(PlayMode::Casual)
    );
    assert_eq!(
        restored
            .launch_mode_preference(other_game)
            .await
            .unwrap()
            .preferred_mode,
        None
    );
    restored
        .save_launch_mode(None, Some(PlayMode::Hardcore))
        .await
        .unwrap();
    restored.save_launch_mode(game, None).await.unwrap();
    assert_eq!(
        restored
            .launch_mode_preference(game)
            .await
            .unwrap()
            .preferred_mode,
        Some(PlayMode::Hardcore)
    );
    assert_eq!(
        library.launch_mode_preference(game).await.unwrap(),
        preference
    );
}

#[tokio::test]
async fn a_notification_draft_cannot_replace_a_newer_saved_profile() {
    let (_temp, _, library) = setup().await;
    let location = LibraryLocation::Explicit(library.database_path().into());
    let game = NonZeroU32::new(762);
    let scope = NotificationScope::new(game, Some("Handheld")).unwrap();
    let large = NotificationChoices {
        size: Some(NotificationSize::Large),
        ..NotificationChoices::default()
    };
    let changed = |result: rabbitden_core::Result<_>| {
        assert_eq!(
            result.unwrap_err().code(),
            ErrorCode::NotificationProfileChanged
        );
    };

    let created = location
        .replace_notification_profile(&scope, large.clone(), None)
        .await
        .unwrap();
    let opened = created.profile.unwrap().updated_at;
    // A second draft that also started from "no profile" is refused.
    changed(
        location
            .replace_notification_profile(&scope, NotificationChoices::default(), None)
            .await,
    );

    // A change saved elsewhere after the draft opened makes the draft stale.
    location
        .save_notification_profile(
            &scope,
            NotificationProfileChange {
                sound: rabbitden_core::NotificationChoiceChange::Set(false),
                ..NotificationProfileChange::default()
            },
        )
        .await
        .unwrap();
    changed(
        location
            .replace_notification_profile(&scope, NotificationChoices::default(), Some(&opened))
            .await,
    );
    let view = location
        .notification_profile_view(game, Some(" Handheld "))
        .await
        .unwrap();
    let current = view.profile.unwrap();
    assert_eq!(current.choices.sound, Some(false));
    assert_eq!(view.effective.size.value, NotificationSize::Large);
    assert_eq!(
        view.effective.size.source,
        NotificationChoiceSource::GameOnDevice
    );

    // The current version may replace it; empty choices remove the profile.
    let removed = location
        .replace_notification_profile(
            &scope,
            NotificationChoices::default(),
            Some(&current.updated_at),
        )
        .await
        .unwrap();
    assert!(removed.removed && removed.profile.is_none());
    let view = location
        .notification_profile_view(game, Some("Handheld"))
        .await
        .unwrap();
    assert!(view.profile.is_none());
    assert_eq!(
        view.effective.size.source,
        NotificationChoiceSource::Default
    );
}

#[tokio::test]
async fn occupied_replacement_rejects_noninventory_changes_and_preserves_live_readers() {
    let (temp, games, local) = setup().await;
    fs::write(games.join("old.bin"), b"old source").unwrap();
    let old = local.scan(&games).await.unwrap();
    let root = local.database_path().parent().unwrap();
    let target = WorkspaceRestoreTarget::Directory(root);
    let replacement_games = temp.path().join("replacement");
    fs::create_dir(&replacement_games).unwrap();
    fs::write(replacement_games.join("new.bin"), b"new source").unwrap();
    let incoming = Library::open(temp.path().join("incoming/library.sqlite3"))
        .await
        .unwrap();
    let new = incoming.scan(&replacement_games).await.unwrap();
    let accepted_folder = temp.path().join("pending-folder");
    fs::create_dir(&accepted_folder).unwrap();
    let location = LibraryLocation::Explicit(local.database_path().into());
    let portable = temp.path().join("pending.sqlite3");
    location.export_portable_library(&portable).await.unwrap();
    incoming
        .bind_portable_root(&portable, &old.root_id, &accepted_folder, None)
        .await
        .unwrap();
    let source = temp.path().join("incoming-backup.sqlite3");
    LibraryLocation::Explicit(incoming.database_path().into())
        .backup_workspace(&source)
        .await
        .unwrap();
    let stale = temp.path().join("stale-destination.sqlite3");
    location.backup_workspace(&stale).await.unwrap();
    let review = preview_workspace_replacement(&source, &stale, target)
        .await
        .unwrap();
    let before = local.library_overview().await.unwrap();
    let tree = DocumentTree::new("example.provider", &[42]).unwrap();
    local.register_android_tree(&tree, None).await.unwrap();
    assert_eq!(
        local.library_overview().await.unwrap().revision,
        before.revision
    );
    let error = replace_workspace(&source, &stale, target, &review.fingerprint)
        .await
        .unwrap_err();
    assert_eq!(error.code(), ErrorCode::WorkspaceRestoreUnavailable);

    let preserved = temp.path().join("current-destination.sqlite3");
    location.backup_workspace(&preserved).await.unwrap();
    let unfinished = temp.path().join("unfinished.sqlite3");
    fs::copy(&source, &unfinished).unwrap();
    let mut archive =
        SqliteConnection::connect_with(&SqliteConnectOptions::new().filename(&unfinished))
            .await
            .unwrap();
    let changed =
        sqlx::query("UPDATE scan_jobs SET state = 'running', scan_id = NULL WHERE id = ?")
            .bind(&new.job_id)
            .execute(&mut archive)
            .await
            .unwrap();
    assert_eq!(changed.rows_affected(), 1);
    archive.close().await.unwrap();
    let error = preview_workspace_replacement(&unfinished, &preserved, target)
        .await
        .unwrap_err();
    assert!(
        matches!(error, Error::WorkspaceRestoreUnavailable(_)),
        "{error}"
    );
    let review = preview_workspace_replacement(&source, &preserved, target)
        .await
        .unwrap();
    assert_eq!(review.pending_copy_comparison.only_in_backup, 1);
    let mut reader = SqliteConnection::connect_with(
        &SqliteConnectOptions::new()
            .filename(local.database_path())
            .read_only(true),
    )
    .await
    .unwrap();
    let mut live_read = reader.begin().await.unwrap();
    let observed: String =
        sqlx::query_scalar("SELECT id FROM library_roots WHERE storage_kind = 'desktop_directory'")
            .fetch_one(&mut *live_read)
            .await
            .unwrap();
    assert_eq!(observed, old.root_id);
    let receipt = replace_workspace(&source, &preserved, target, &review.fingerprint)
        .await
        .unwrap();
    assert_ne!(receipt.revision, before.revision);
    let pinned: String =
        sqlx::query_scalar("SELECT id FROM library_roots WHERE storage_kind = 'desktop_directory'")
            .fetch_one(&mut *live_read)
            .await
            .unwrap();
    assert_eq!(pinned, old.root_id);
    live_read.commit().await.unwrap();
    reader.close().await.unwrap();
    let snapshot = local.snapshot().await.unwrap();
    assert!(snapshot.roots.iter().any(|root| root.id == new.root_id));
    assert_eq!(snapshot.entries.len(), 1);
    assert_eq!(snapshot.entries[0].file_name, "new.bin");
    let restored_portable = temp.path().join("restored-portable.sqlite3");
    let exported = location
        .export_portable_library(restored_portable)
        .await
        .unwrap();
    assert_eq!(exported.copy_count, 2);

    let undo = preview_workspace_replacement_undo(&preserved, &source, target)
        .await
        .unwrap();
    let added_provider = DocumentTree::new("example.later-provider", &[57]).unwrap();
    local
        .register_android_tree(&added_provider, None)
        .await
        .unwrap();
    assert_eq!(
        local.library_overview().await.unwrap().revision,
        receipt.revision
    );
    let error = undo_workspace_replacement(&preserved, &source, target, &undo.fingerprint)
        .await
        .unwrap_err();
    assert!(
        matches!(error, Error::WorkspaceRestoreUnavailable(_)),
        "{error}"
    );
    assert_eq!(
        local.snapshot().await.unwrap().entries[0].file_name,
        "new.bin"
    );
}

#[tokio::test]
async fn replacement_and_undo_review_show_save_only_differences() {
    let (temp, games, library) = setup().await;
    let original = games.join("cartridge.bin");
    fs::write(&original, b"fixture cartridge").unwrap();
    library.scan(&games).await.unwrap();
    let copy = library.snapshot().await.unwrap().entries.remove(0);
    let first_save = temp.path().join("first.srm");
    let later_save = temp.path().join("later.srm");
    fs::write(&first_save, b"first save").unwrap();
    fs::write(&later_save, b"later save").unwrap();
    let initial = library
        .snapshot_selected_save(&copy.id, &copy.sha256, &first_save)
        .await
        .unwrap();
    let location = LibraryLocation::Explicit(library.database_path().into());
    let incoming = temp.path().join("incoming.sqlite3");
    location.backup_workspace(&incoming).await.unwrap();
    let later = library
        .snapshot_selected_save(&copy.id, &copy.sha256, &later_save)
        .await
        .unwrap();
    let preserved = temp.path().join("preserved.sqlite3");
    location.backup_workspace(&preserved).await.unwrap();
    let target = WorkspaceRestoreTarget::Directory(library.database_path().parent().unwrap());

    let occupied = preview_workspace_restore(&incoming, target).await.unwrap();
    let comparison = occupied.inventory_comparison.unwrap();
    assert_eq!(comparison.files.changed, 0);
    assert_eq!(comparison.save_snapshots.only_in_destination, 1);
    let review = preview_workspace_replacement(&incoming, &preserved, target)
        .await
        .unwrap();
    assert_eq!(review.inventory_comparison.save_snapshots.only_in_backup, 0);
    assert_eq!(
        review
            .inventory_comparison
            .save_snapshots
            .only_in_destination,
        1
    );
    assert_eq!(review.inventory_comparison.save_snapshots.changed, 0);
    let still_saved = library.save_snapshots(&copy.id, None).await.unwrap();
    assert_eq!(still_saved.snapshots[0].id, later.id);

    replace_workspace(&incoming, &preserved, target, &review.fingerprint)
        .await
        .unwrap();
    let installed = library.save_snapshots(&copy.id, None).await.unwrap();
    assert_eq!(installed.snapshots.len(), 1);
    assert_eq!(installed.snapshots[0].id, initial.id);
    let undo = preview_workspace_replacement_undo(&preserved, &incoming, target)
        .await
        .unwrap();
    assert_eq!(undo.inventory_comparison.save_snapshots.only_in_backup, 1);
    assert_eq!(
        undo.inventory_comparison.save_snapshots.only_in_destination,
        0
    );
    undo_workspace_replacement(&preserved, &incoming, target, &undo.fingerprint)
        .await
        .unwrap();
    let restored = library.save_snapshots(&copy.id, None).await.unwrap();
    assert_eq!(restored.snapshots[0].id, later.id);
    assert_eq!(restored.snapshots[1].id, initial.id);
    assert_eq!(fs::read(&original).unwrap(), b"fixture cartridge");
    assert_eq!(fs::read(&later_save).unwrap(), b"later save");
}

#[tokio::test]
async fn portable_inventory_preserves_only_desktop_anchors_and_rejects_unsafe_paths() {
    let (temp, folder, library) = setup().await;
    let nested = folder.join("nested");
    fs::create_dir(&nested).unwrap();
    for index in 0..129 {
        fs::write(nested.join(format!("{index:03}.bin")), b"private bytes").unwrap();
    }
    let scan = library.scan(&folder).await.unwrap();
    let file = nested.join("000.bin");
    fs::remove_file(file).unwrap();
    library.refresh_root(&scan.root_id).await.unwrap();
    let inventory = library.snapshot().await.unwrap();
    let missing = inventory
        .entries
        .iter()
        .find(|file| file.availability == Availability::Missing)
        .unwrap();
    let tree = DocumentTree::new("example.private-provider", &[12345]).unwrap();
    let provider_id = library.register_android_tree(&tree, None).await.unwrap();

    let mut local = SqliteConnection::connect_with(
        &SqliteConnectOptions::new().filename(library.database_path()),
    )
    .await
    .unwrap();
    for index in 0..64 {
        sqlx::query("INSERT INTO library_roots (id, locator, added_at) VALUES (?, ?, ?)")
            .bind(format!("{index:032x}"))
            .bind(format!("/private-device/folder-{index}"))
            .bind("2026-01-01T00:00:00Z")
            .execute(&mut local)
            .await
            .unwrap();
    }
    local.close().await.unwrap();

    let location = LibraryLocation::Explicit(library.database_path().into());
    let path = temp.path().join("portable.sqlite3");
    let export = location.export_portable_library(&path).await.unwrap();
    assert_eq!((export.root_count, export.copy_count), (65, 129));
    assert_eq!(export.roots.len(), 64);
    let remainder = inspect_portable_library(
        &path,
        export.next_after.as_deref(),
        Some(&export.fingerprint),
    )
    .await
    .unwrap();
    assert_eq!(remainder.roots.len(), 1);
    assert!(remainder.next_after.is_none());
    let mut read = SqliteConnection::connect_with(&SqliteConnectOptions::new().filename(&path))
        .await
        .unwrap();
    let persisted: (String, String) =
        sqlx::query_as("SELECT root_id, relative_path FROM portable_copies WHERE id = ?")
            .bind(&missing.id)
            .fetch_one(&mut read)
            .await
            .unwrap();
    assert_eq!(persisted, (scan.root_id, "nested/000.bin".into()));
    let data = fs::read(&path).unwrap();
    let bytes = String::from_utf8_lossy(&data);
    for excluded in [
        "/private-device",
        folder.to_str().unwrap(),
        "example.private-provider",
        provider_id.as_str(),
        "private bytes",
        missing.sha256.as_str(),
        "scan_history",
        "availability",
    ] {
        assert!(!bytes.contains(excluded), "{excluded}");
    }

    sqlx::query("UPDATE portable_copies SET relative_path = '../outside.bin' WHERE id = ?")
        .bind(&missing.id)
        .execute(&mut read)
        .await
        .unwrap();
    read.close().await.unwrap();
    assert_eq!(
        inspect_portable_library(&path, None, None)
            .await
            .unwrap_err()
            .code(),
        ErrorCode::InvalidStoredData,
    );
    let analyzed = temp.path().join("analyzed.sqlite3");
    location.export_portable_library(&analyzed).await.unwrap();
    let mut read = SqliteConnection::connect_with(&SqliteConnectOptions::new().filename(&analyzed))
        .await
        .unwrap();
    inspect_portable_library(&analyzed, None, None)
        .await
        .unwrap();
    sqlx::query("ANALYZE").execute(&mut read).await.unwrap();
    read.close().await.unwrap();
    let error = inspect_portable_library(&analyzed, None, None)
        .await
        .unwrap_err();
    assert!(matches!(error, Error::InvalidStoredValue(_)), "{error}");

    let mut source = SqliteConnection::connect_with(
        &SqliteConnectOptions::new().filename(library.database_path()),
    )
    .await
    .unwrap();
    sqlx::query("UPDATE library_entries SET relative_path = '../outside.bin' WHERE id = ?")
        .bind(&missing.id)
        .execute(&mut source)
        .await
        .unwrap();
    source.close().await.unwrap();
    let rejected = temp.path().join("rejected");
    fs::create_dir(&rejected).unwrap();
    let error = location
        .export_portable_library(rejected.join("portable.sqlite3"))
        .await
        .unwrap_err();
    assert!(matches!(error, Error::InvalidStoredValue(_)), "{error}");
    assert_eq!(fs::read_dir(rejected).unwrap().count(), 0);
}

#[tokio::test]
async fn portable_binding_rolls_back_prior_batches_on_a_copy_id_conflict() {
    let (temp, folder, source) = setup().await;
    for index in 0..129 {
        fs::write(folder.join(format!("{index:03}.bin")), b"source").unwrap();
    }
    let root = source.scan(&folder).await.unwrap().root_id;
    let artifact = temp.path().join("portable.sqlite3");
    LibraryLocation::Explicit(source.database_path().into())
        .export_portable_library(&artifact)
        .await
        .unwrap();

    let existing = temp.path().join("existing");
    let replacement = temp.path().join("local");
    fs::create_dir(&existing).unwrap();
    fs::create_dir(&replacement).unwrap();
    fs::write(existing.join("already-indexed.bin"), b"local").unwrap();
    fs::write(existing.join("another.bin"), b"local second file").unwrap();
    let workspace = Library::open(temp.path().join("destination/library.sqlite3"))
        .await
        .unwrap();
    workspace.scan(&existing).await.unwrap();
    let before = workspace.snapshot().await.unwrap();
    let before_overview = workspace.library_overview().await.unwrap();
    let request = LibraryPageRequest {
        root_id: None,
        availability: None,
        query: None,
        page_size: 1,
        cursor: None,
    };
    let before_page = workspace.library_page(request.clone()).await.unwrap();
    assert!(before_page.next_cursor.is_some());
    let conflict = &before.entries[0].id;
    let mut export =
        SqliteConnection::connect_with(&SqliteConnectOptions::new().filename(&artifact))
            .await
            .unwrap();
    sqlx::query("UPDATE portable_copies SET id = ? WHERE relative_path = '128.bin'")
        .bind(conflict)
        .execute(&mut export)
        .await
        .unwrap();
    export.close().await.unwrap();
    inspect_portable_library(&artifact, None, None)
        .await
        .unwrap();

    let error = workspace
        .bind_portable_root(&artifact, &root, &replacement, None)
        .await
        .unwrap_err();
    assert!(matches!(error, Error::InvalidStoredValue(_)), "{error}");
    let after = workspace.snapshot().await.unwrap();
    assert_eq!(
        serde_json::to_value(before).unwrap(),
        serde_json::to_value(after).unwrap(),
    );
    let mut local = SqliteConnection::connect_with(
        &SqliteConnectOptions::new().filename(workspace.database_path()),
    )
    .await
    .unwrap();
    let pending: i64 = sqlx::query_scalar("SELECT count(*) FROM portable_copy_anchors")
        .fetch_one(&mut local)
        .await
        .unwrap();
    local.close().await.unwrap();
    assert_eq!(pending, 0);
    assert_eq!(
        workspace.library_overview().await.unwrap().revision,
        before_overview.revision
    );

    let valid = temp.path().join("valid.sqlite3");
    LibraryLocation::Explicit(source.database_path().into())
        .export_portable_library(&valid)
        .await
        .unwrap();
    workspace
        .bind_portable_root(&valid, &root, &replacement, None)
        .await
        .unwrap();
    let bound = workspace.library_overview().await.unwrap();
    assert_eq!(bound.roots.len(), 2);
    assert_ne!(bound.revision, before_overview.revision);
    assert_eq!(
        bound.last_scan.unwrap().job_id,
        before_overview.last_scan.unwrap().job_id,
    );
    let old_page = workspace
        .library_page(LibraryPageRequest {
            cursor: before_page.next_cursor,
            ..request
        })
        .await
        .unwrap_err();
    assert_eq!(old_page.code(), ErrorCode::LibraryChanged);
}

#[tokio::test]
async fn destination_backup_requires_the_reviewed_occupied_path() {
    let (temp, folder, library) = setup().await;
    let source = folder.join("source.bin");
    fs::write(&source, b"fixture").unwrap();
    library.scan(&folder).await.unwrap();
    let database = library.database_path();
    let destination = WorkspaceRestoreTarget::Directory(database.parent().unwrap());
    let output = temp.path().join("destination-backup.sqlite3");

    let moved_path = temp.path().join("other.sqlite3");
    let error = backup_restore_destination(destination, moved_path.to_str().unwrap(), &output)
        .await
        .unwrap_err();
    assert_eq!(error.code(), ErrorCode::WorkspaceRestoreChanged);
    assert!(!output.exists());

    let reviewed = database.to_str().unwrap();
    let receipt = backup_restore_destination(destination, reviewed, &output)
        .await
        .unwrap();
    assert_eq!((receipt.roots, receipt.files), (1, 1));
    assert_eq!(receipt.source_channel, None);
    assert_eq!(inspect_workspace_backup(&output).await.unwrap().files, 1);
    let bytes = fs::read(&output).unwrap();
    let error = backup_restore_destination(destination, reviewed, &output)
        .await
        .unwrap_err();
    assert_eq!(error.code(), ErrorCode::BackupDestinationInUse);
    assert_eq!(fs::read(&output).unwrap(), bytes);
    assert_eq!(fs::read(&source).unwrap(), b"fixture");
    assert_eq!(library.snapshot().await.unwrap().entries.len(), 1);
}

#[cfg(unix)]
#[tokio::test]
async fn destination_backup_refuses_a_database_redirected_after_review() {
    use rabbitden_core::{LibraryLocation, preview_workspace_restore};

    let (temp, _, other) = setup().await;
    let original_archive = temp.path().join("original.sqlite3");
    LibraryLocation::Explicit(other.database_path().into())
        .backup_workspace(&original_archive)
        .await
        .unwrap();
    let directory = temp.path().join("reviewed");
    let workspace = Library::open(directory.join("library.sqlite3"))
        .await
        .unwrap();
    let selected = WorkspaceRestoreTarget::Directory(&directory);
    let plan = preview_workspace_restore(&original_archive, selected)
        .await
        .unwrap();
    assert!(plan.inventory_comparison.is_some());
    drop(workspace);
    let path = directory.join("library.sqlite3");
    fs::rename(&path, directory.join("original.sqlite3")).unwrap();
    std::os::unix::fs::symlink(other.database_path(), &path).unwrap();

    let output = temp.path().join("redirected backup.sqlite3");
    let error = backup_restore_destination(selected, &plan.database_path, &output)
        .await
        .unwrap_err();
    assert_eq!(error.code(), ErrorCode::WorkspaceRestoreChanged);
    assert!(!output.exists());
}

#[tokio::test]
async fn provider_tree_identity_survives_reopen_and_stays_out_of_desktop_paths() {
    let (temp, games, library) = setup().await;
    let original = DocumentTree::new("example.provider", &[0x61, 0xd800]).unwrap();
    let different_code_units = DocumentTree::new("example.provider", &[0x61, 0xfffd]).unwrap();
    let different_provider = DocumentTree::new("example.other", &[0x61, 0xd800]).unwrap();

    let (first, repeated) = tokio::join!(
        library.register_android_tree(&original, None),
        library.register_android_tree(&original, None),
    );
    let root_id = first.unwrap();
    assert_eq!(repeated.unwrap(), root_id);
    assert_ne!(
        library
            .register_android_tree(&different_code_units, None)
            .await
            .unwrap(),
        root_id
    );
    assert_ne!(
        library
            .register_android_tree(&different_provider, None)
            .await
            .unwrap(),
        root_id
    );
    fs::write(games.join("ordinary-file.bin"), b"local bytes").unwrap();
    let desktop = library.scan(&games).await.unwrap();
    assert_ne!(desktop.root_id, root_id);
    drop(library);

    let library = Library::open(temp.path().join("state/library.sqlite3"))
        .await
        .unwrap();
    assert_eq!(
        library
            .register_android_tree(&original, None)
            .await
            .unwrap(),
        root_id
    );
    let snapshot = library.snapshot().await.unwrap();
    assert_eq!(snapshot.roots.len(), 1);
    assert_eq!(snapshot.roots[0].id, desktop.root_id);
    let overview = library.library_overview().await.unwrap();
    assert_eq!(overview.roots.len(), 1);
    assert_eq!(overview.roots[0].root.id, desktop.root_id);
    assert_eq!(
        library.refresh_root(&root_id).await.unwrap_err().code(),
        ErrorCode::RootNotFound
    );
    assert_eq!(
        library
            .rebind_root(&root_id, &games)
            .await
            .unwrap_err()
            .code(),
        ErrorCode::RootNotFound
    );
    assert_eq!(
        library
            .register_android_tree(&original, None)
            .await
            .unwrap(),
        root_id
    );
}

#[tokio::test]
async fn provider_observations_and_listings_keep_distinct_storage_contracts() {
    let (temp, games, library) = setup().await;
    let tree = DocumentTree::new("example.provider", &[1]).unwrap();
    let root = library.register_android_tree(&tree, None).await.unwrap();
    let first = [0x61, 0xd800];
    let other = [0x61, 0xfffd];
    let original = fingerprint_reader(b"same bytes".as_slice(), None, || Ok(())).unwrap();
    let first_copy = library
        .record_android_document(&root, &first, &original)
        .await
        .unwrap();
    let other_copy = library
        .record_android_document(&root, &other, &original)
        .await
        .unwrap();
    assert_ne!(first_copy, other_copy);
    let alternate_tree = DocumentTree::new("example.provider", &[2]).unwrap();
    let alternate_root = library
        .register_android_tree(&alternate_tree, None)
        .await
        .unwrap();
    let scoped_copy = library
        .record_android_document(&alternate_root, &first, &original)
        .await
        .unwrap();
    assert_ne!(first_copy, scoped_copy);
    let revised = fingerprint_reader(b"updated".as_slice(), None, || Ok(())).unwrap();
    assert_eq!(
        library
            .record_android_document(&root, &first, &revised)
            .await
            .unwrap(),
        first_copy
    );

    let desktop = library.scan(&games).await.unwrap();
    assert_eq!(
        library
            .record_android_document(&desktop.root_id, &first, &original)
            .await
            .unwrap_err()
            .code(),
        ErrorCode::RootNotFound
    );
    let mut stored = SqliteConnection::connect_with(
        &SqliteConnectOptions::new()
            .filename(library.database_path())
            .read_only(true),
    )
    .await
    .unwrap();
    let records = sqlx::query_as::<_, (Vec<u8>, String, i64, String)>(
        "SELECT document_id, copy_id, size_bytes, sha256 FROM provider_document_observations WHERE root_id = ? ORDER BY document_id",
    ).bind(&root).fetch_all(&mut stored).await.unwrap();
    assert_eq!(
        records,
        vec![
            (
                vec![0x61, 0, 0, 0xd8],
                first_copy.clone(),
                revised.size_bytes as i64,
                revised.sha256.clone(),
            ),
            (
                vec![0x61, 0, 0xfd, 0xff],
                other_copy,
                original.size_bytes as i64,
                original.sha256
            ),
        ]
    );
    assert!(library.snapshot().await.unwrap().entries.is_empty());
    assert_eq!(library.library_overview().await.unwrap().counts.files, 0);
    assert!(
        library
            .android_inventory_page(&root, 4, None)
            .await
            .unwrap()
            .files
            .is_empty()
    );
    assert_eq!(
        library
            .publish_android_inventory(
                &root,
                temp.path(),
                [Ok(AndroidInventoryFile {
                    document_id: first.to_vec(),
                    display_name: "File reported by Android".into(),
                    declared_size: None,
                })],
            )
            .await
            .unwrap(),
        1
    );
    let published = library
        .android_inventory_page(&root, 4, None)
        .await
        .unwrap();

    let archive = temp.path().join("provider-backup.sqlite3");
    LibraryLocation::Explicit(library.database_path().to_owned())
        .backup_workspace(&archive)
        .await
        .unwrap();
    let recovered = temp.path().join("restored");
    fs::create_dir(&recovered).unwrap();
    let target = WorkspaceRestoreTarget::Directory(&recovered);
    let review = preview_workspace_restore(&archive, target).await.unwrap();
    restore_workspace_backup(&archive, target, review.fingerprint.as_deref().unwrap())
        .await
        .unwrap();
    let restored = Library::open(recovered.join("library.sqlite3"))
        .await
        .unwrap();
    assert_eq!(
        restored.register_android_tree(&tree, None).await.unwrap(),
        root
    );
    let recovered_listing = restored
        .android_inventory_page(&root, 4, None)
        .await
        .unwrap();
    assert_eq!(recovered_listing.files, published.files);
    assert_eq!(recovered_listing.completed_at, published.completed_at);
    assert_eq!(
        restored
            .record_android_document(&root, &first, &revised)
            .await
            .unwrap(),
        first_copy
    );
}

#[tokio::test]
async fn a_deep_scan_excludes_its_scratch_file_from_the_selected_tree() {
    let temp = TempDir::new().unwrap();
    let mut parent = temp.path().to_owned();
    for _ in 0..14 {
        parent = parent.join("child");
        fs::create_dir(&parent).unwrap();
    }
    let file = parent.join("original.bin");
    fs::write(&file, b"original").unwrap();
    let library = Library::open(parent.join("library.sqlite3")).await.unwrap();
    let report = library.scan(temp.path()).await.unwrap();
    assert!(report.complete);
    assert_eq!(report.files_scanned, 1);
    assert_eq!(report.issue_count, 0);
    assert_eq!(fs::read(&file).unwrap(), b"original");
    assert!(fs::read_dir(&parent).unwrap().all(|entry| {
        !entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".rabbitden-scan-")
    }));
}

#[tokio::test]
async fn scan_persists_fingerprints_and_preserves_sources_without_claiming_ra_support() {
    let (temp, games, library) = setup().await;
    fs::create_dir(games.join("nested")).unwrap();
    fs::write(games.join("sample.sfc"), b"abc").unwrap();
    fs::write(games.join("nested/notes.txt"), b"user notes").unwrap();
    let report = library.scan(&games).await.unwrap();
    assert!(report.complete);
    assert_eq!(report.files_scanned, 2);
    assert_eq!(report.files_added, 2);
    assert_eq!(fs::read(games.join("sample.sfc")).unwrap(), b"abc");
    assert_eq!(
        fs::read(games.join("nested/notes.txt")).unwrap(),
        b"user notes"
    );

    let reopened = Library::open(temp.path().join("state/library.sqlite3"))
        .await
        .unwrap();
    let snapshot = reopened.snapshot().await.unwrap();
    assert_eq!(snapshot.roots.len(), 1);
    assert_eq!(snapshot.entries.len(), 2);
    assert!(
        snapshot
            .entries
            .iter()
            .all(|e| e.compatibility == Compatibility::NotChecked)
    );
    let sample = snapshot
        .entries
        .iter()
        .find(|e| e.file_name == "sample.sfc")
        .unwrap();
    assert_eq!(
        sample.sha256,
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(sample.size_bytes, 3);
    let second = reopened.scan(&games).await.unwrap();
    assert_eq!(report.root_id, second.root_id);
    assert_eq!(second.files_unchanged, 2);
    assert_eq!(second.files_added, 0);
    assert_eq!(reopened.snapshot().await.unwrap().entries.len(), 2);
}

#[tokio::test]
async fn separate_workspaces_allocate_distinct_identities_for_the_same_source() {
    let (temp, games, library) = setup().await;
    fs::write(games.join("sample.bin"), b"synthetic bytes").unwrap();
    let other = Library::open(temp.path().join("other/library.sqlite3"))
        .await
        .unwrap();
    let first = library.scan(&games).await.unwrap();
    let second = other.scan(&games).await.unwrap();
    assert_ne!(first.root_id, second.root_id);
    let first_entry = library.snapshot().await.unwrap().entries.remove(0);
    let second_entry = other.snapshot().await.unwrap().entries.remove(0);
    assert_ne!(first_entry.id, second_entry.id);
    assert_eq!(first_entry.sha256, second_entry.sha256);
}

#[tokio::test]
async fn a_watch_cannot_write_into_a_replaced_or_undone_workspace() {
    let (temp, games, library) = setup().await;
    let original = games.join("game.gb");
    fs::write(&original, b"original").unwrap();
    let first_scan = library.scan(&games).await.unwrap();
    let root = first_scan.root_id;
    let location = LibraryLocation::Explicit(library.database_path().into());
    let target = WorkspaceRestoreTarget::Directory(library.database_path().parent().unwrap());
    let incoming = temp.path().join("older.sqlite3");
    let preserved = temp.path().join("current.sqlite3");
    location.backup_workspace(&incoming).await.unwrap();
    fs::write(&original, b"current").unwrap();
    library.refresh_root(&root).await.unwrap();
    location.backup_workspace(&preserved).await.unwrap();

    let old_watch = library.review_watch_root(&root).await.unwrap();
    let open_picker = library
        .review_root_rebind(&root, &first_scan.root_path)
        .await
        .unwrap();
    let review = preview_workspace_replacement(&incoming, &preserved, target)
        .await
        .unwrap();
    let replaced = replace_workspace(&incoming, &preserved, target, &review.fingerprint)
        .await
        .unwrap();
    assert!(!library.watch_binding_is_current(&old_watch).await.unwrap());
    assert!(matches!(
        library.refresh_watched_root(&old_watch).await,
        Err(Error::RootBindingChanged)
    ));
    assert!(matches!(
        library
            .rebind_reviewed_root(open_picker.clone(), &games)
            .await,
        Err(Error::RootBindingChanged)
    ));
    assert_eq!(
        library.library_overview().await.unwrap().revision,
        replaced.revision
    );

    let installed_watch = library.review_watch_root(&root).await.unwrap();
    let undo = preview_workspace_replacement_undo(&preserved, &incoming, target)
        .await
        .unwrap();
    let restored = undo_workspace_replacement(&preserved, &incoming, target, &undo.fingerprint)
        .await
        .unwrap();
    for obsolete in [old_watch, installed_watch] {
        assert!(!library.watch_binding_is_current(&obsolete).await.unwrap());
        assert!(matches!(
            library.refresh_watched_root(&obsolete).await,
            Err(Error::RootBindingChanged)
        ));
    }
    assert!(matches!(
        library.rebind_reviewed_root(open_picker, &games).await,
        Err(Error::RootBindingChanged)
    ));
    assert_eq!(
        library.library_overview().await.unwrap().revision,
        restored.revision
    );
    let fresh = library.review_watch_root(&root).await.unwrap();
    assert!(library.watch_binding_is_current(&fresh).await.unwrap());
    assert_eq!(
        library.refresh_watched_root(&fresh).await.unwrap().root_id,
        root
    );
    assert_eq!(fs::read(original).unwrap(), b"current");
}

#[tokio::test]
async fn a_completed_rebind_invalidates_a_watch_even_after_returning_to_the_same_directory() {
    let (temp, original, library) = setup().await;
    fs::write(original.join("original.bin"), b"source bytes").unwrap();
    let root_id = library.scan(&original).await.unwrap().root_id;
    let watch = library.review_watch_root(&root_id).await.unwrap();
    let replacement = temp.path().join("replacement");
    fs::create_dir(&replacement).unwrap();

    library.rebind_root(&root_id, &replacement).await.unwrap();
    library.rebind_root(&root_id, &original).await.unwrap();
    let before = library.library_overview().await.unwrap();
    fs::write(original.join("later.bin"), b"later source").unwrap();

    let error = library.refresh_watched_root(&watch).await.unwrap_err();
    assert_eq!(error.code(), ErrorCode::RootBindingChanged);
    assert_eq!(
        library.library_overview().await.unwrap().revision,
        before.revision
    );

    let current = library.review_watch_root(&root_id).await.unwrap();
    let report = library.refresh_watched_root(&current).await.unwrap();
    assert_eq!(report.files_scanned, 2);
    assert_eq!(
        fs::read(original.join("original.bin")).unwrap(),
        b"source bytes"
    );
}

#[cfg(windows)]
#[tokio::test]
async fn watch_preflight_refuses_a_substituted_ntfs_folder() {
    let (temp, games, library) = setup().await;
    let file_name = "sample.bin";
    let game_bytes = b"same bytes in two different folders";
    fs::write(games.join(file_name), game_bytes).unwrap();
    let root_id = library.scan(&games).await.unwrap().root_id;
    let mut db = SqliteConnection::connect_with(
        &SqliteConnectOptions::new()
            .filename(library.database_path())
            .read_only(true),
    )
    .await
    .unwrap();
    let has_ntfs_binding: bool = sqlx::query_scalar(
        "SELECT windows_ntfs_identity IS NOT NULL FROM library_roots WHERE id = ?",
    )
    .bind(&root_id)
    .fetch_one(&mut db)
    .await
    .unwrap();
    db.close().await.unwrap();
    if !has_ntfs_binding {
        return;
    }
    let before = library.library_overview().await.unwrap();
    let original = temp.path().join("original");
    let substitute = temp.path().join("substitute");
    fs::rename(&games, &original).unwrap();
    fs::create_dir(&games).unwrap();
    fs::write(games.join(file_name), game_bytes).unwrap();
    assert!(
        matches!(
            library.review_watch_root(&root_id).await,
            Err(Error::RootBindingChanged)
        ),
        "A substituted folder must be refused before a watcher can subscribe"
    );
    assert_eq!(
        library.library_overview().await.unwrap().revision,
        before.revision
    );
    fs::rename(&games, &substitute).unwrap();
    fs::rename(&original, &games).unwrap();
    let watch = library.review_watch_root(&root_id).await.unwrap();
    #[cfg(feature = "desktop-notifications")]
    assert!(rabbitden_core::DesktopNotifications::subscribe(watch.clone()).is_ok());
    let refreshed = library.refresh_watched_root(&watch).await.unwrap();
    assert_eq!(refreshed.root_id, root_id);
    assert_eq!(refreshed.files_unchanged, 1);
    assert_eq!(fs::read(games.join(file_name)).unwrap(), game_bytes);
    assert_eq!(fs::read(substitute.join(file_name)).unwrap(), game_bytes);
}

#[tokio::test]
async fn rebind_preserves_entries_and_refuses_another_registered_root() {
    let (temp, original, library) = setup().await;
    fs::write(original.join("keep.bin"), b"retained").unwrap();
    fs::write(original.join("missing.bin"), b"unavailable at replacement").unwrap();
    let root_id = library.scan(&original).await.unwrap().root_id;

    let occupied = temp.path().join("other-root");
    fs::create_dir(&occupied).unwrap();
    let other_id = library.scan(&occupied).await.unwrap().root_id;
    let before = library.snapshot().await.unwrap();
    let error = library.rebind_root(&root_id, &occupied).await.unwrap_err();
    assert_eq!(error.code(), rabbitden_core::ErrorCode::RootPathInUse);
    let missing_root = library.rebind_root("unknown", &occupied).await.unwrap_err();
    assert_eq!(missing_root.code(), rabbitden_core::ErrorCode::RootNotFound);
    assert_eq!(
        serde_json::to_value(library.snapshot().await.unwrap()).unwrap(),
        serde_json::to_value(&before).unwrap(),
    );

    let replacement = temp.path().join("replacement");
    fs::create_dir(&replacement).unwrap();
    fs::rename(original.join("keep.bin"), replacement.join("keep.bin")).unwrap();
    let reviewed_path = before
        .roots
        .iter()
        .find(|root| root.id == root_id)
        .unwrap()
        .path
        .clone();
    let review = library
        .review_root_rebind(&root_id, &reviewed_path)
        .await
        .unwrap();
    let report = library
        .rebind_reviewed_root(review.clone(), &replacement)
        .await
        .unwrap();
    assert_eq!(report.root_id, root_id);
    assert_eq!(report.files_unchanged, 1);
    assert_eq!(report.files_missing, 1);
    let after = library.snapshot().await.unwrap();
    let stale = library
        .rebind_reviewed_root(review, &original)
        .await
        .unwrap_err();
    assert_eq!(stale.code(), rabbitden_core::ErrorCode::RootBindingChanged);
    assert_eq!(
        serde_json::to_value(library.snapshot().await.unwrap()).unwrap(),
        serde_json::to_value(&after).unwrap(),
    );
    assert!(after.roots.iter().any(|root| root.id == other_id));
    let replacement = fs::canonicalize(&replacement).unwrap();
    for previous_entry in before.entries {
        let entry = after
            .entries
            .iter()
            .find(|entry| entry.id == previous_entry.id)
            .unwrap();
        assert_eq!(entry.root_id, root_id);
        assert_eq!(entry.first_seen_at, previous_entry.first_seen_at);
        assert_eq!(entry.sha256, previous_entry.sha256);
        assert_eq!(
            std::path::Path::new(&entry.path),
            replacement.join(&entry.relative_path),
        );
    }
    assert_eq!(fs::read(replacement.join("keep.bin")).unwrap(), b"retained");
    assert_eq!(
        fs::read(original.join("missing.bin")).unwrap(),
        b"unavailable at replacement"
    );
}

#[tokio::test]
async fn a_same_path_rebind_invalidates_the_folder_picker_review() {
    let (temp, original, library) = setup().await;
    let contents = b"fixture";
    fs::write(original.join("keep.bin"), contents).unwrap();
    let first = library.scan(&original).await.unwrap();
    let root_id = &first.root_id;
    let review = library
        .review_root_rebind(root_id, &first.root_path)
        .await
        .unwrap();
    library.refresh_root(root_id).await.unwrap();
    assert_eq!(
        library
            .review_root_rebind(root_id, &first.root_path)
            .await
            .unwrap(),
        review
    );

    let rebound = library.rebind_root(root_id, &original).await.unwrap();
    assert_eq!(rebound.root_path, first.root_path);
    assert_eq!(rebound.files_unchanged, 1);
    let before = library.library_overview().await.unwrap();
    let replacement = temp.path().join("picker-destination");
    fs::create_dir(&replacement).unwrap();
    fs::write(replacement.join("keep.bin"), contents).unwrap();
    let stale = library
        .rebind_reviewed_root(review, &replacement)
        .await
        .unwrap_err();
    assert_eq!(stale.code(), rabbitden_core::ErrorCode::RootBindingChanged);
    assert_eq!(
        library.library_overview().await.unwrap().revision,
        before.revision
    );
    assert_eq!(
        library.scan_activity().await.unwrap().latest.unwrap().id,
        rebound.job_id
    );

    let fresh = library
        .review_root_rebind(root_id, &first.root_path)
        .await
        .unwrap();
    let moved = library
        .rebind_reviewed_root(fresh, &replacement)
        .await
        .unwrap();
    assert_eq!(&moved.root_id, root_id);
    assert_eq!(moved.files_unchanged, 1);
    assert_eq!(fs::read(original.join("keep.bin")).unwrap(), contents);
    assert_eq!(fs::read(replacement.join("keep.bin")).unwrap(), contents);
}

#[cfg(unix)]
#[tokio::test]
async fn incomplete_rebind_does_not_publish_the_replacement() {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};
    let (temp, original, library) = setup().await;
    fs::write(original.join("fixture.bin"), b"known").unwrap();
    let root_id = library.scan(&original).await.unwrap().root_id;
    let before = library.snapshot().await.unwrap();
    let replacement = temp.path().join("replacement");
    fs::create_dir(&replacement).unwrap();
    fs::write(replacement.join(OsStr::from_bytes(b"bad-\xff")), b"unknown").unwrap();
    let error = library
        .rebind_root(&root_id, &replacement)
        .await
        .unwrap_err();
    assert_eq!(error.code(), rabbitden_core::ErrorCode::RebindIncomplete);
    assert_eq!(
        serde_json::to_value(library.snapshot().await.unwrap()).unwrap(),
        serde_json::to_value(before).unwrap(),
    );
}

#[tokio::test]
async fn empty_and_streamed_files_keep_standard_sha256_fingerprints() {
    let (_temp, games, library) = setup().await;
    fs::write(games.join("empty.bin"), b"").unwrap();
    // RFC 6234's million-'a' vector crosses the scanner's read-buffer boundary.
    fs::write(games.join("streamed.bin"), vec![b'a'; 1_000_000]).unwrap();
    let report = library.scan(&games).await.unwrap();
    assert!(report.complete);
    assert_eq!(report.files_scanned, 2);
    let snapshot = library.snapshot().await.unwrap();
    for (name, expected) in [
        (
            "empty.bin",
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
        ),
        (
            "streamed.bin",
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0",
        ),
    ] {
        let entry = snapshot
            .entries
            .iter()
            .find(|entry| entry.file_name == name)
            .unwrap();
        assert_eq!(entry.sha256, expected, "{name}");
    }
}

#[tokio::test]
async fn same_size_and_mtime_changes_are_rehashed() {
    let (_temp, games, library) = setup().await;
    let path = games.join("sample.bin");
    fs::write(&path, b"abc").unwrap();
    library.scan(&games).await.unwrap();
    let original = fs::metadata(&path).unwrap().modified().unwrap();
    let first = library.snapshot().await.unwrap().entries.remove(0);
    fs::write(&path, b"xyz").unwrap();
    fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_times(fs::FileTimes::new().set_modified(original))
        .unwrap();
    let report = library.scan(&games).await.unwrap();
    let updated = library.snapshot().await.unwrap().entries.remove(0);
    assert_eq!(report.files_updated, 1);
    assert_eq!(report.files_unchanged, 0);
    assert_eq!(first.id, updated.id);
    assert_eq!(first.first_seen_at, updated.first_seen_at);
    assert_ne!(first.sha256, updated.sha256);
}

#[tokio::test]
async fn missing_files_remain_in_history_and_can_reappear() {
    let (_temp, games, library) = setup().await;
    let path = games.join("sample.bin");
    fs::write(&path, b"abc").unwrap();
    library.scan(&games).await.unwrap();
    let original_id = library.snapshot().await.unwrap().entries[0].id.clone();
    fs::remove_file(&path).unwrap();
    let report = library.scan(&games).await.unwrap();
    assert_eq!(report.files_missing, 1);
    assert_eq!(
        library.snapshot().await.unwrap().entries[0].availability,
        Availability::Missing
    );
    fs::write(&path, b"abc").unwrap();
    let report = library.scan(&games).await.unwrap();
    let entry = library.snapshot().await.unwrap().entries.remove(0);
    assert_eq!(report.files_updated, 1);
    assert_eq!(entry.id, original_id);
    assert_eq!(entry.availability, Availability::Present);
}

#[tokio::test]
async fn scan_does_not_inventory_its_own_database_or_journal() {
    let temp = TempDir::new().unwrap();
    let library = Library::open(temp.path().join("library.sqlite3"))
        .await
        .unwrap();
    fs::write(temp.path().join("sample.txt"), b"abc").unwrap();
    let report = library.scan(temp.path()).await.unwrap();
    assert_eq!(report.files_scanned, 1);
    assert_eq!(
        library.snapshot().await.unwrap().entries[0].file_name,
        "sample.txt"
    );
}

#[tokio::test]
async fn invalid_root_and_corrupt_database_fail_without_resetting_data() {
    let (temp, games, library) = setup().await;
    let file = games.join("sample.txt");
    fs::write(&file, b"abc").unwrap();
    library.scan(&games).await.unwrap();
    assert!(library.scan(&file).await.is_err());
    assert!(library.scan(games.join("does-not-exist")).await.is_err());
    assert_eq!(library.snapshot().await.unwrap().entries.len(), 1);
    let corrupt = temp.path().join("corrupt.sqlite3");
    fs::write(&corrupt, b"not a database").unwrap();
    assert!(Library::open(&corrupt).await.is_err());
    assert_eq!(fs::read(&corrupt).unwrap(), b"not a database");

    // An older application must refuse a database migrated by a newer build,
    // without replacing it or discarding the inventory that is already there.
    let database_path = temp.path().join("state/library.sqlite3");
    let pool = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(&database_path),
    )
    .await
    .unwrap();
    sqlx::query("INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time) VALUES (9999, 'future fixture', 1, x'00', 0)")
        .execute(&pool).await.unwrap();
    let error = Library::open(&database_path).await.err().unwrap();
    assert_eq!(error.code(), rabbitden_core::ErrorCode::MigrationError);
    let retained: i64 = sqlx::query_scalar("SELECT count(*) FROM library_entries")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(retained, 1);
}

#[cfg(unix)]
#[tokio::test]
async fn skips_symlinks_and_partial_scans_do_not_mark_unseen_files_missing() {
    use std::{
        ffi::OsString,
        os::unix::{ffi::OsStringExt, fs::symlink},
    };
    let (temp, games, library) = setup().await;
    let original = games.join("original.bin");
    fs::write(&original, b"abc").unwrap();
    let outside = temp.path().join("outside");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("private.bin"), b"must not be indexed").unwrap();
    symlink(&outside, games.join("linked-directory")).unwrap();
    symlink(outside.join("private.bin"), games.join("linked-file")).unwrap();
    let report = library.scan(&games).await.unwrap();
    assert_eq!(report.files_scanned, 1);
    assert_eq!(report.symlinks_skipped, 2);
    fs::remove_file(original).unwrap();
    let unrepresentable = games.join(OsString::from_vec(vec![b'f', 0xff]));
    fs::write(&unrepresentable, b"invalid UTF-8 path").unwrap();
    let partial = library.scan(&games).await.unwrap();
    assert!(!partial.complete);
    assert_eq!(partial.issue_count, 1);
    let issues = library
        .scan_issues(rabbitden_core::ScanIssuePageRequest {
            job_id: partial.job_id,
            page_size: 10,
            cursor: None,
        })
        .await
        .unwrap();
    assert_eq!(
        issues.issues[0].code,
        rabbitden_core::ScanIssueCode::UnsupportedPath
    );
    assert_eq!(partial.files_missing, 0);
    assert_eq!(
        library.snapshot().await.unwrap().entries[0].availability,
        Availability::Present
    );
    fs::remove_file(unrepresentable).unwrap();
    assert_eq!(library.scan(&games).await.unwrap().files_missing, 1);
}
