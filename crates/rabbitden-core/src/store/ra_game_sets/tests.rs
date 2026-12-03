use super::*;
use crate::{
    LibraryLocation, WorkspaceRestoreTarget, preview_workspace_restore, restore_workspace_backup,
};
use serde_json::{Value, json};

const GAME: u32 = 101;

fn capture(game_id: u32, captured_at: &str, sets: &[(u32, &str)]) -> Value {
    let link = |id: u32| json!({"type": SET_RESOURCE, "id": id.to_string()});
    let included = sets
        .iter()
        .map(|(id, kind)| {
            let mut resource = link(*id);
            resource["attributes"] = json!({
                "title": if *kind == "core" { None } else { Some("Synthetic subset") },
                "achievementsPublished": 3,
                "updatedAt": "2026-01-01T00:00:00.000000Z",
                "types": [{"gameId": game_id, "type": kind}]
            });
            resource
        })
        .collect::<Vec<_>>();
    json!({
        "formatVersion": 1,
        "gameId": game_id,
        "statusCode": 200,
        "sourceUrl": source_url(game_id),
        "capturedAt": captured_at,
        "response": {
            "data": {
                "type": "games",
                "id": game_id.to_string(),
                "relationships": {"achievementSets": {"data": sets.iter().map(|(id, _)| link(*id)).collect::<Vec<_>>()}}
            },
            "included": included
        }
    })
}

async fn import(library: &Library, file: &Path, document: &Value) -> Result<RaGameSets> {
    tokio::fs::write(file, document.to_string())
        .await
        .map_err(|source| Error::Io {
            path: file.into(),
            source,
        })?;
    library.import_ra_game_sets(file).await
}

#[tokio::test]
async fn complete_game_set_capture_replaces_its_scope_and_survives_recovery() {
    let temp = tempfile::tempdir().unwrap();
    let location = LibraryLocation::Explicit(temp.path().join("library.sqlite3"));
    let library = location.open().await.unwrap();
    let file = temp.path().join("sets.json");
    assert!(library.ra_game_sets(GAME).await.unwrap().is_none());

    let before = capture(
        GAME,
        "2026-01-01T00:00:00Z",
        &[
            (94, "exclusive"),
            (91, "core"),
            (92, "challenge"),
            (93, "will_be_bonus"),
        ],
    );
    let initial = import(&library, &file, &before).await.unwrap();
    let expected = [
        (91, RaSetKind::Base),
        (92, RaSetKind::Challenge),
        (93, RaSetKind::PlannedBonus),
        (94, RaSetKind::Exclusive),
    ];
    assert_eq!(
        initial
            .sets
            .iter()
            .map(|set| (set.set_id, set.kind))
            .collect::<Vec<_>>(),
        expected
    );
    let replay = import(&library, &file, &before).await.unwrap();
    assert_eq!(replay.capture_sha256, initial.capture_sha256);

    let other = capture(GAME + 1, "2026-01-01T00:00:00Z", &[(92, "specialty")]);
    import(&library, &file, &other).await.unwrap();
    let changed = capture(GAME, "2026-01-02T00:00:00Z", &[(91, "core"), (93, "bonus")]);
    let mut partial = changed.clone();
    partial["response"]["included"]
        .as_array_mut()
        .unwrap()
        .pop();
    let mut next_page = changed.clone();
    next_page["response"]["data"]["relationships"]["achievementSets"]["links"] =
        json!({"next": "/next"});
    let mut last_page = changed.clone();
    last_page["response"]["data"]["relationships"]["achievementSets"]["links"] =
        json!({"prev": "/previous", "next": null});
    let mut page_metadata = changed.clone();
    page_metadata["response"]["meta"] = json!({"page": {"currentPage": 2, "lastPage": 2}});
    let mut response_error = changed.clone();
    response_error["response"]["errors"] = json!([{"status": "500"}]);
    let mut wrong_game = changed.clone();
    wrong_game["response"]["included"][1]["attributes"]["types"][0]["gameId"] = (GAME + 1).into();
    let duplicate = capture(GAME, "2026-01-02T00:00:00Z", &[(91, "core"), (91, "bonus")]);
    let invalid_type = capture(GAME, "2026-01-02T00:00:00Z", &[(91, "unknown-kind")]);
    for invalid in [
        partial,
        next_page,
        last_page,
        page_metadata,
        response_error,
        wrong_game,
        duplicate,
        invalid_type,
    ] {
        assert!(import(&library, &file, &invalid).await.is_err());
    }
    assert_eq!(
        library
            .ra_game_sets(GAME)
            .await
            .unwrap()
            .unwrap()
            .capture_sha256,
        initial.capture_sha256
    );

    let latest = import(&library, &file, &changed).await.unwrap();
    let ids = latest.sets.iter().map(|set| set.set_id).collect::<Vec<_>>();
    assert_eq!(ids, [91, 93]);
    assert_eq!(latest.sets[1].kind, RaSetKind::Bonus);
    assert!(import(&library, &file, &before).await.is_err());
    let empty = capture(GAME, "2026-01-03T00:00:00Z", &[]);
    import(&library, &file, &empty).await.unwrap();
    assert!(
        library
            .ra_game_sets(GAME)
            .await
            .unwrap()
            .unwrap()
            .sets
            .is_empty()
    );
    assert_eq!(
        library.ra_game_sets(GAME + 1).await.unwrap().unwrap().sets[0].kind,
        RaSetKind::Specialty
    );

    let backup = temp.path().join("workspace-backup.sqlite3");
    location.backup_workspace(&backup).await.unwrap();
    let dest = temp.path().join("restored");
    tokio::fs::create_dir(&dest).await.unwrap();
    let target = WorkspaceRestoreTarget::Directory(&dest);
    let preview = preview_workspace_restore(&backup, target).await.unwrap();
    restore_workspace_backup(&backup, target, preview.fingerprint.as_deref().unwrap())
        .await
        .unwrap();
    let restored = Library::open(dest.join("library.sqlite3")).await.unwrap();
    assert!(
        restored
            .ra_game_sets(GAME)
            .await
            .unwrap()
            .unwrap()
            .sets
            .is_empty()
    );
    assert_eq!(
        restored.ra_game_sets(GAME + 1).await.unwrap().unwrap().sets[0].set_id,
        92
    );
}
