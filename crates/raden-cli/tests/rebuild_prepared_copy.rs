use rabbitden_core::{
    Availability, Error, Library, RaLocalNesPatchFormat, RaNesPatchResult, RaPreparation,
    RaPreparedCopyOpen, RaPreparedCopyRecovery, RaPreparedCopyRecoveryInput, RaSavedPreparedRelink,
};
use serde_json::{Value, json};
use std::{fs, process::Command};

async fn import_listing(
    library: &Library,
    root: &std::path::Path,
    captured_at: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    let listing = root.join("listing.json");
    fs::write(
        &listing,
        json!({
            "formatVersion": 1, "systemId": 7, "pageGameId": 111, "listedHashCount": 4,
            "title": "Synthetic cartridge", "capturedAt": captured_at,
            "sourceUrl": "https://retroachievements.org/game/111/hashes",
            "hashes": [
                {"md5": "ce338fe6899778aacfc28414f2d9498b", "labels": []},
                {"md5": "1fa1a68d91c777b236f25a4f5f5b6f8a", "labels": []},
                {"md5": "a35f999ea2bf186f2591c0010cc02d78", "labels": []},
                {"md5": "b83492b0bc20dd094e71e7f070ce2ee0", "labels": []}
            ]
        })
        .to_string(),
    )?;
    Ok(library.import_ra_capture(&listing).await?.capture_sha256)
}

#[tokio::test]
async fn rebuilds_only_the_recorded_ips_version_and_keeps_its_copy_and_save() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let games = root.join("games");
    let workspace = root.join("workspace");
    let prepared_folder = games.join("prepared-folder");
    fs::create_dir_all(&prepared_folder).unwrap();
    let source_path = games.join("source.nes");
    let mut source = vec![0_u8; 16 + 16_384];
    source[..5].copy_from_slice(b"NES\x1a\x01");
    fs::write(&source_path, &source).unwrap();
    let patch_path = root.join("local.ips");
    let patch = b"PATCH\x00\x00\x10\x00\x01\x2aEOF";
    fs::write(&patch_path, patch).unwrap();
    let mut prepared_bytes = source.clone();
    prepared_bytes[16] = 42;
    let mut changed_bytes = source.clone();
    changed_bytes[16] = 43;
    fs::write(root.join("wrong.ips"), b"PATCH\x00\x00\x10\x00\x01\x2bEOF").unwrap();
    let library = Library::open(workspace.join("library.sqlite3"))
        .await
        .unwrap();
    library.scan(&games).await.unwrap();
    let original = library.snapshot().await.unwrap().entries.remove(0);

    import_listing(&library, root, "2026-01-01T00:00:00Z")
        .await
        .unwrap();
    let RaNesPatchResult::Ready { review } = library
        .review_nes_patch(
            &original.id,
            &original.sha256,
            111,
            &patch_path,
            Some(&original.sha256),
        )
        .await
        .unwrap()
    else {
        panic!("Expected a reviewed IPS patch");
    };
    let RaNesPatchResult::Saved { copy, .. } = library
        .save_reviewed_nes_patch(review, &patch_path, &prepared_folder.join("prepared.nes"))
        .await
        .unwrap()
    else {
        panic!("Expected a recorded desktop preparation");
    };
    let output = copy.output.clone();
    let saved_history = library
        .prepared_copy_history(&original.id, None)
        .await
        .unwrap();
    assert_eq!(saved_history.copies.len(), 1);
    assert_eq!(saved_history.copies[0].output, output.to_str().unwrap());
    assert_eq!(
        saved_history.copies[0].recovery,
        Some(RaPreparedCopyRecovery::LocalNes {
            format: RaLocalNesPatchFormat::Ips
        })
    );
    let receipt_bytes = serde_json::to_vec(&RaPreparation::Prepared { copy }).unwrap();
    let receipt = root.join("prepared.json");
    fs::write(&receipt, &receipt_bytes).unwrap();
    let reopen = || library.open_prepared_copy_receipt(&receipt, &original.id, &original.sha256);
    let RaPreparedCopyOpen::Opened { entry } = reopen().await.unwrap() else {
        panic!("Expected the original prepared copy");
    };
    let save_path = root.join("prepared.srm");
    fs::write(&save_path, b"previous save").unwrap();
    let saved = library
        .snapshot_selected_save(&entry.id, &entry.sha256, &save_path)
        .await
        .unwrap();

    let run = |workspace: &str, receipt: &str, patch: &str, expected| {
        let result = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(root)
            .args([
                "--data-dir",
                workspace,
                "--json",
                "rebuild-prepared-copy",
                receipt,
                "--ips-patch",
                patch,
            ])
            .output()
            .unwrap();
        assert_eq!(
            result.status.code(),
            Some(expected),
            "{receipt}, {patch}: {result:?}"
        );
        serde_json::from_slice::<Value>(&result.stdout).unwrap()
    };
    fs::remove_file(&output).unwrap();
    library.scan(&games).await.unwrap();
    let missing = library.library_overview().await.unwrap().revision;

    assert_eq!(
        run("another-workspace", "prepared.json", "local.ips", 1)["error"]["code"],
        "invalid_stored_data"
    );
    let redirect = games.join("other.nes");
    let mut changed_receipt: Value = serde_json::from_slice(&receipt_bytes).unwrap();
    changed_receipt["copy"]["output"] = json!(redirect);
    fs::write(root.join("redirected.json"), changed_receipt.to_string()).unwrap();
    assert_eq!(
        run("workspace", "redirected.json", "local.ips", 1)["error"]["code"],
        "invalid_stored_data"
    );
    assert!(!redirect.exists());
    let wrong_patch = run("workspace", "prepared.json", "wrong.ips", 1);
    assert_eq!(wrong_patch["state"], "patch_rejected");
    assert!(!output.exists());
    assert_eq!(library.library_overview().await.unwrap().revision, missing);

    let result = run("workspace", "prepared.json", "local.ips", 0);
    assert_eq!(result["state"], "prepared");
    assert_eq!(result["copy"]["outputSha256"], entry.sha256);
    assert_eq!(fs::read(&output).unwrap(), prepared_bytes);
    assert_eq!(library.library_overview().await.unwrap().revision, missing);
    assert_eq!(
        run("workspace", "prepared.json", "local.ips", 1)["state"],
        "output_exists"
    );
    let RaPreparedCopyOpen::Opened { entry: reopened } = reopen().await.unwrap() else {
        panic!("Expected the genuine receipt to reopen the rebuilt copy");
    };
    assert_eq!(reopened.id, entry.id);
    assert_eq!(reopened.availability, Availability::Present);
    let saved_after = library
        .manual_save_snapshots(&reopened.id, None)
        .await
        .unwrap();
    assert_eq!(saved_after.snapshots[0].id, saved.id);

    fs::remove_file(&output).unwrap();
    library.scan(&games).await.unwrap();
    let missing = library.library_overview().await.unwrap().revision;
    let output_path = output.to_str().unwrap();
    let open_saved =
        || library.open_saved_prepared_copy(&original.id, &original.sha256, output_path);
    assert!(matches!(
        open_saved().await.unwrap(),
        RaPreparedCopyOpen::OutputMissing
    ));
    let rebuild_saved = |patch: &std::path::Path| {
        library.rebuild_saved_prepared_copy(
            &original.id,
            &original.sha256,
            output_path,
            RaPreparedCopyRecoveryInput::LocalNes {
                format: RaLocalNesPatchFormat::Ips,
                patch: patch.to_owned(),
            },
        )
    };
    let wrong_patch_path = root.join("wrong.ips");
    assert!(matches!(
        rebuild_saved(&wrong_patch_path).await.unwrap(),
        RaPreparation::PatchRejected { .. }
    ));
    assert!(!output.exists());
    assert_eq!(library.library_overview().await.unwrap().revision, missing);
    assert!(matches!(
        rebuild_saved(&patch_path).await.unwrap(),
        RaPreparation::Prepared { .. }
    ));
    assert_eq!(fs::read(&output).unwrap(), prepared_bytes);
    assert_eq!(library.library_overview().await.unwrap().revision, missing);
    let RaPreparedCopyOpen::Opened { entry: recovered } = open_saved().await.unwrap() else {
        panic!("Expected the stored history to reopen the exact rebuilt copy");
    };
    assert_eq!(recovered.id, entry.id);
    assert_eq!(recovered.sha256, entry.sha256);
    assert_eq!(
        library
            .manual_save_snapshots(&recovered.id, None)
            .await
            .unwrap()
            .snapshots[0]
            .id,
        saved.id
    );

    fs::write(&output, &changed_bytes).unwrap();
    library.scan(&games).await.unwrap();
    fs::remove_file(&output).unwrap();
    library.scan(&games).await.unwrap();
    let changed = library.library_overview().await.unwrap().revision;
    assert_eq!(
        run("workspace", "prepared.json", "local.ips", 1)["error"]["code"],
        "invalid_stored_data"
    );
    assert!(!output.exists());
    assert_eq!(library.library_overview().await.unwrap().revision, changed);

    fs::write(&output, &prepared_bytes).unwrap();
    library.scan(&games).await.unwrap();
    library.scan(&prepared_folder).await.unwrap();
    assert_eq!(
        library
            .snapshot()
            .await
            .unwrap()
            .entries
            .iter()
            .filter(|item| item.file_name == "prepared.nes")
            .count(),
        2
    );
    fs::remove_file(&output).unwrap();
    library.scan(&games).await.unwrap();
    library.scan(&prepared_folder).await.unwrap();
    let overlapping = library.library_overview().await.unwrap().revision;
    assert!(matches!(
        open_saved().await.unwrap(),
        RaPreparedCopyOpen::LocationOccupied
    ));
    let refusal = run("workspace", "prepared.json", "local.ips", 1);
    assert_eq!(refusal["error"]["code"], "invalid_stored_data");
    assert!(!output.exists());
    assert_eq!(
        library.library_overview().await.unwrap().revision,
        overlapping
    );
    assert_eq!(fs::read(&receipt).unwrap(), receipt_bytes);
    assert_eq!(fs::read(&source_path).unwrap(), source);
    assert_eq!(fs::read(&patch_path).unwrap(), patch);
    assert_eq!(fs::read(&save_path).unwrap(), b"previous save");
}

#[tokio::test]
async fn rebuilds_the_recorded_bps_and_refuses_another_patch_with_the_same_output() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let games = root.join("games");
    fs::create_dir(&games).unwrap();
    let source_path = games.join("source.nes");
    let mut source = vec![0_u8; 16 + 16_384];
    source[..5].copy_from_slice(b"NES\x1a\x01");
    fs::write(&source_path, &source).unwrap();
    let mut expected = source.clone();
    expected[16] = 42;

    // Both patches change byte 16 to 42. Only the second patch contains metadata.
    let patch = b"BPS1\x10\xff\x10\xff\x80\xbc\x81\x2a\x78\x7e\x82\xf4\x8d\xaf\x63\x4d\xe1\xee\x6a\x64\xaf\x0e\x15";
    let alternative = b"BPS1\x10\xff\x10\xff\x83alt\xbc\x81\x2a\x78\x7e\x82\xf4\x8d\xaf\x63\x4d\xe1\xee\x6a\xb0\xca\x68\x79";
    let patch_path = root.join("local.bps");
    let alternative_path = root.join("alternative.bps");
    fs::write(&patch_path, patch).unwrap();
    fs::write(&alternative_path, alternative).unwrap();
    let library = Library::open(root.join("workspace/library.sqlite3"))
        .await
        .unwrap();
    library.scan(&games).await.unwrap();
    let original = library.snapshot().await.unwrap().entries.remove(0);
    import_listing(&library, root, "2026-01-01T00:00:00Z")
        .await
        .unwrap();
    let review = async |path| {
        let RaNesPatchResult::Ready { review } = library
            .review_nes_patch(&original.id, &original.sha256, 111, path, None)
            .await
            .unwrap()
        else {
            panic!("Expected a reviewed BPS patch");
        };
        review
    };
    let exact = review(&patch_path).await;
    let equivalent = review(&alternative_path).await;
    assert_eq!(equivalent.output_sha256, exact.output_sha256);
    assert_ne!(equivalent.patch_sha256, exact.patch_sha256);
    let RaNesPatchResult::Saved { copy, .. } = library
        .save_reviewed_nes_patch(exact, &patch_path, &games.join("prepared.nes"))
        .await
        .unwrap()
    else {
        panic!("Expected a recorded BPS preparation");
    };
    let output = copy.output.clone();
    let history = library
        .prepared_copy_history(&original.id, None)
        .await
        .unwrap();
    assert_eq!(
        history.copies[0].recovery,
        Some(RaPreparedCopyRecovery::LocalNes {
            format: RaLocalNesPatchFormat::Bps
        })
    );
    let receipt = root.join("prepared.json");
    fs::write(
        &receipt,
        serde_json::to_vec(&RaPreparation::Prepared { copy }).unwrap(),
    )
    .unwrap();
    let reopen = || {
        library.open_saved_prepared_copy(&original.id, &original.sha256, output.to_str().unwrap())
    };
    let RaPreparedCopyOpen::Opened { entry } = reopen().await.unwrap() else {
        panic!("Expected to open the prepared copy");
    };
    fs::remove_file(&output).unwrap();
    library.scan(&games).await.unwrap();
    import_listing(&library, root, "2026-01-02T00:00:00Z")
        .await
        .unwrap();
    assert!(matches!(
        reopen().await.unwrap(),
        RaPreparedCopyOpen::OutputMissing
    ));
    let missing = library.library_overview().await.unwrap().revision;

    let run = |flags: &[&str], code| {
        let result = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(root)
            .args([
                "--data-dir",
                "workspace",
                "--json",
                "rebuild-prepared-copy",
                "prepared.json",
            ])
            .args(flags)
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(code), "{flags:?}: {result:?}");
        serde_json::from_slice::<Value>(&result.stdout).unwrap()
    };
    assert_eq!(run(&[], 1)["error"]["code"], "invalid_stored_data");
    assert_eq!(
        run(&["--ips-patch", "local.bps"], 1)["error"]["code"],
        "invalid_stored_data"
    );
    assert_eq!(
        run(&["--bps-patch", "alternative.bps"], 1)["state"],
        "patch_rejected"
    );
    assert!(!output.exists());
    assert_eq!(library.library_overview().await.unwrap().revision, missing);
    assert_eq!(run(&["--bps-patch", "local.bps"], 0)["state"], "prepared");
    assert_eq!(fs::read(&output).unwrap(), expected);
    assert_eq!(fs::read(source_path).unwrap(), source);
    let RaPreparedCopyOpen::Opened { entry: recovered } = reopen().await.unwrap() else {
        panic!("Expected to open the rebuilt copy");
    };
    assert_eq!(recovered.id, entry.id);
}

#[tokio::test]
async fn rebuilds_the_recorded_unpatched_version_at_its_verified_location() {
    let temp = tempfile::tempdir().unwrap();
    let root = fs::canonicalize(temp.path()).unwrap();
    let root = root.as_path();
    let games = root.join("games");
    fs::create_dir(&games).unwrap();
    let original = games.join("source.nes");
    // The cartridge exceeds a one-MiB budget but fits the default source limit.
    let mut image = vec![0; 16 + 65 * 16_384];
    image[..5].copy_from_slice(b"NES\x1a\x41");
    fs::write(&original, &image).unwrap();
    let library = Library::open(root.join("workspace/library.sqlite3"))
        .await
        .unwrap();
    library.scan(&games).await.unwrap();
    let source = library.snapshot().await.unwrap().entries.remove(0);
    let adjacent_save = games.join("source.srm");
    fs::write(&adjacent_save, b"original cartridge save").unwrap();
    let capture = import_listing(&library, root, "2026-01-01T00:00:00Z")
        .await
        .unwrap();
    let output = games.join("prepared.nes");
    let prepare =
        |destination: &std::path::Path, source_sha256: &str, listing_sha256: &str, code| {
            let output = Command::new(env!("CARGO_BIN_EXE_raden"))
                .current_dir(root)
                .args([
                    "--data-dir",
                    "workspace",
                    "--json",
                    "prepared-copy-history",
                    &source.id,
                    "prepare",
                ])
                .arg(destination)
                .args([
                    "--system-id",
                    "7",
                    "--page-game-id",
                    "111",
                    "--source-sha256",
                    source_sha256,
                    "--listing-sha256",
                    listing_sha256,
                ])
                .output()
                .unwrap();
            assert_eq!(output.status.code(), Some(code), "{output:?}");
            serde_json::from_slice::<Value>(&output.stdout).unwrap()
        };
    let outside = root.join("outside.nes");
    let wrong = "0".repeat(64);
    let revision = library.library_overview().await.unwrap().revision;
    assert_eq!(
        prepare(&output, &wrong, &capture, 1)["state"],
        "copy_rejected"
    );
    assert_eq!(
        prepare(&output, &source.sha256, &wrong, 1)["state"],
        "listing_unverified"
    );
    let refused = prepare(&outside, &source.sha256, &capture, 1);
    assert!(
        refused["error"]["message"]
            .as_str()
            .unwrap()
            .contains("registered Library folder")
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::{PermissionsExt, symlink};

        let outside_dir = root.join("outside");
        fs::create_dir(&outside_dir).unwrap();
        fs::set_permissions(&outside_dir, fs::Permissions::from_mode(0o555)).unwrap();
        let alias = games.join("outside-alias");
        symlink(&outside_dir, &alias).unwrap();
        let refused = prepare(&alias.join("aliased.nes"), &source.sha256, &capture, 1);
        fs::remove_file(alias).unwrap();
        fs::set_permissions(&outside_dir, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(
            refused["error"]["message"]
                .as_str()
                .unwrap()
                .contains("registered Library folder")
        );
        assert!(fs::read_dir(outside_dir).unwrap().next().is_none());
    }
    assert!(!output.exists() && !outside.exists());
    assert_eq!(library.library_overview().await.unwrap().revision, revision);

    let mut saved_receipt = prepare(&output, &source.sha256, &capture, 0);
    assert_eq!(saved_receipt["state"], "prepared");
    assert_eq!(saved_receipt["copy"]["output"], output.to_str().unwrap());
    let receipt = root.join("unpatched.json");
    saved_receipt.sort_all_objects();
    let receipt_bytes = serde_json::to_vec(&saved_receipt).unwrap();
    let output_text = output.to_str().unwrap();
    let reopen = || library.open_saved_prepared_copy(&source.id, &source.sha256, output_text);
    let opened = reopen().await.unwrap();
    let RaPreparedCopyOpen::Opened { entry: prepared } = opened else {
        panic!("Expected the recorded copy to open: {opened:?}");
    };
    fs::remove_file(&output).unwrap();
    let history_command = |workspace, source, request: &[&str], code| {
        let result = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(root)
            .args([
                "--data-dir",
                workspace,
                "--json",
                "prepared-copy-history",
                source,
            ])
            .args(request)
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(code), "{result:?}");
        result.stdout
    };
    let run_open_saved = |source_sha256: &str, extra: &[&str], json: bool| {
        Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(root)
            .args(["--data-dir", "workspace"])
            .args(json.then_some("--json"))
            .args([
                "prepared-copy-history",
                &source.id,
                "open",
                output_text,
                "--source-sha256",
                source_sha256,
            ])
            .args(extra)
            .output()
            .unwrap()
    };
    let open_saved = |extra: &[&str], code| {
        let output = run_open_saved(&source.sha256, extra, true);
        assert_eq!(output.status.code(), Some(code), "{output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    let open_error = |source_sha256: &str, extra: &[&str]| {
        let output = run_open_saved(source_sha256, extra, false);
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        String::from_utf8(output.stderr).unwrap()
    };
    let before = library.library_overview().await.unwrap().revision;
    assert_eq!(open_saved(&[], 1)["state"], "output_missing");
    assert!(open_error(&source.sha256, &[]).contains("Use status with the recorded output"));
    let listing = history_command("workspace", &source.id, &["list"], 0);
    let listing: Value = serde_json::from_slice(&listing).unwrap();
    assert_eq!(listing["copies"].as_array().unwrap().len(), 1);
    assert_eq!(listing["copies"][0]["output"], output_text);
    assert!(listing["copies"][0]["relocatedOutput"].is_null());
    assert!(listing["nextBefore"].is_null());
    let status = |recorded| {
        let bytes = history_command("workspace", &source.id, &["status", recorded], 0);
        serde_json::from_slice::<Value>(&bytes).unwrap()
    };
    let prepared_status = status(output_text);
    assert_eq!(prepared_status["recordedOutput"], output_text);
    assert_eq!(prepared_status["outputSha256"], prepared.sha256);
    assert_eq!(prepared_status["registeredCopy"]["copyId"], prepared.id);
    // Reading status does not turn an unscanned filesystem removal into a stored finding.
    assert_eq!(
        prepared_status["registeredCopy"]["lastRecordedAvailability"],
        "present"
    );
    let reviewed = |registered_path| RaSavedPreparedRelink {
        source_copy_id: source.id.clone(),
        recorded_output: output_text.into(),
        receipt_sha256: prepared_status["receiptSha256"].as_str().unwrap().into(),
        output_sha256: prepared.sha256.clone(),
        copy_id: prepared.id.clone(),
        registered_path,
    };
    let candidate = games.join("found-prepared.nes");
    fs::hard_link(&original, &candidate).unwrap();
    assert!(matches!(
        library.relink_saved_prepared_copy(reviewed(output.clone()), candidate.clone()).await,
        Err(Error::InvalidCopyRelink(message)) if message.contains("links to the original")
    ));
    fs::remove_file(&candidate).unwrap();
    fs::write(&candidate, &image).unwrap();
    assert!(matches!(
        library.relink_saved_prepared_copy(reviewed(games.join("earlier-location.nes")), candidate.clone()).await,
        Err(Error::InvalidCopyRelink(message)) if message.contains("prepared copy moved")
    ));
    assert_eq!(library.library_overview().await.unwrap().revision, before);
    assert!(!output.exists());
    let relink = library
        .relink_saved_prepared_copy(reviewed(output.clone()), candidate.clone())
        .await
        .unwrap();
    assert_eq!(relink.copy_id, prepared.id);
    assert_eq!(relink.path, candidate.to_str().unwrap());
    assert_ne!(library.library_overview().await.unwrap().revision, before);
    assert_eq!(status(output_text)["registeredCopy"]["path"], relink.path);
    fs::rename(&candidate, &output).unwrap();
    library
        .relink_saved_prepared_copy(reviewed(candidate), output.clone())
        .await
        .unwrap();
    fs::remove_file(&output).unwrap();
    let before = library.library_overview().await.unwrap().revision;
    history_command("absent", &source.id, &["status", output_text], 1);
    history_command("workspace", &prepared.id, &["status", output_text], 1);
    assert!(!root.join("absent").exists());
    let cursor = json!({
        "recordedAt": listing["copies"][0]["recordedAt"],
        "output": output_text,
    })
    .to_string();
    let next = history_command("workspace", &source.id, &["list", "--before", &cursor], 0);
    let next: Value = serde_json::from_slice(&next).unwrap();
    assert_eq!(next["copies"], json!([]));
    history_command("absent", &source.id, &["list"], 1);
    assert!(!root.join("absent").exists());
    let export = ["export", output_text, "unpatched.json"];
    history_command("workspace", &prepared.id, &export, 1);
    assert!(!receipt.exists());
    history_command("workspace", &source.id, &export, 0);
    assert_eq!(fs::read(&receipt).unwrap(), receipt_bytes);
    history_command("workspace", &source.id, &export, 1);
    assert_eq!(fs::read(&receipt).unwrap(), receipt_bytes);
    assert!(!output.exists());
    assert_eq!(library.library_overview().await.unwrap().revision, before);

    let rebuild = |code| {
        let result = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(root)
            .args([
                "--data-dir",
                "workspace",
                "--json",
                "rebuild-prepared-copy",
                "unpatched.json",
            ])
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(code), "{result:?}");
        serde_json::from_slice::<Value>(&result.stdout).unwrap()
    };
    let rebuild_saved = |source_sha256, extra: &[&str], code| {
        let stdout = history_command(
            "workspace",
            &source.id,
            &[
                &["rebuild", output_text, "--source-sha256", source_sha256][..],
                extra,
            ]
            .concat(),
            code,
        );
        serde_json::from_slice::<Value>(&stdout).unwrap()
    };
    assert_eq!(rebuild(0)["state"], "prepared");
    assert_eq!(fs::read(&output).unwrap(), image);

    // A separate preparation with no inventory row still reserves its destination.
    let reserved = games.join("reserved.nes");
    assert!(matches!(
        library
            .prepare_reviewed_nes_copy(
                &source.id,
                source.sha256.clone(),
                111,
                capture.clone(),
                &reserved
            )
            .await
            .unwrap(),
        RaPreparation::Prepared { .. }
    ));
    fs::remove_file(&reserved).unwrap();

    let in_transit = root.join("in-transit.nes");
    fs::rename(&output, &in_transit).unwrap();
    let relocated = games.join("moved/prepared.nes");
    fs::create_dir(relocated.parent().unwrap()).unwrap();
    library.scan(&games).await.unwrap();
    fs::copy(&in_transit, &reserved).unwrap();
    assert!(matches!(
        library
            .relink_cartridge(&prepared.id, &prepared.sha256, reserved.clone())
            .await,
        Err(rabbitden_core::Error::InvalidCopyRelink(_))
    ));
    // Relinking a separately scanned copy cannot bind a receipt that was never opened.
    library.scan(&games).await.unwrap();
    let separate = library
        .snapshot()
        .await
        .unwrap()
        .entries
        .into_iter()
        .find(|entry| entry.path == reserved.to_str().unwrap())
        .unwrap();
    fs::rename(&reserved, root.join("separate-in-transit.nes")).unwrap();
    library.scan(&games).await.unwrap();
    let separate_location = games.join("moved/separate.nes");
    fs::rename(root.join("separate-in-transit.nes"), &separate_location).unwrap();
    library
        .relink_cartridge(&separate.id, &separate.sha256, separate_location)
        .await
        .unwrap();
    let read_before = library.library_overview().await.unwrap().revision;
    let missing = status(output_text);
    assert_eq!(
        missing["registeredCopy"],
        json!({
            "copyId": prepared.id,
            "path": output_text,
            "lastRecordedAvailability": "missing",
            "storedFingerprintMatchesReceipt": true,
            "locateExtension": "nes",
        })
    );
    assert!(status(reserved.to_str().unwrap())["registeredCopy"].is_null());
    let status_text = Command::new(env!("CARGO_BIN_EXE_raden"))
        .current_dir(root)
        .args([
            "--data-dir",
            "workspace",
            "prepared-copy-history",
            &source.id,
            "status",
            output_text,
        ])
        .output()
        .unwrap();
    assert!(status_text.status.success());
    assert!(
        String::from_utf8(status_text.stdout)
            .unwrap()
            .contains("run raden relink-cartridge")
    );
    assert_eq!(
        library.library_overview().await.unwrap().revision,
        read_before
    );

    let relink = |code| {
        let result = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(root)
            .args(["--data-dir", "workspace", "--json", "relink-cartridge"])
            .arg(missing["registeredCopy"]["copyId"].as_str().unwrap())
            .arg(missing["outputSha256"].as_str().unwrap())
            .arg(&relocated)
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(code), "{result:?}");
        serde_json::from_slice::<Value>(&result.stdout).unwrap()
    };
    fs::write(&relocated, b"different cartridge").unwrap();
    assert_eq!(relink(1)["error"]["code"], "invalid_copy_relink");
    assert_eq!(
        library.library_overview().await.unwrap().revision,
        read_before
    );
    assert_eq!(fs::read(&relocated).unwrap(), b"different cartridge");
    fs::remove_file(&relocated).unwrap();
    fs::rename(in_transit, &relocated).unwrap();
    assert_eq!(relink(0)["copyId"], prepared.id);
    let moved_status = status(output_text);
    assert_eq!(moved_status["registeredCopy"]["copyId"], prepared.id);
    assert_eq!(
        moved_status["registeredCopy"]["path"],
        relocated.to_str().unwrap()
    );
    assert_eq!(
        moved_status["registeredCopy"]["lastRecordedAvailability"],
        "present"
    );

    let listing = history_command("workspace", &source.id, &["list"], 0);
    let listing: Value = serde_json::from_slice(&listing).unwrap();
    let records = listing["copies"].as_array().unwrap();
    let record = records
        .iter()
        .find(|item| item["output"] == output_text)
        .unwrap();
    assert_eq!(record["relocatedOutput"], relocated.to_str().unwrap());
    let separate_record = records
        .iter()
        .find(|item| item["output"] == reserved.to_str().unwrap())
        .unwrap();
    assert!(separate_record["relocatedOutput"].is_null());
    let RaPreparedCopyOpen::Opened { entry: moved } = reopen().await.unwrap() else {
        panic!("Expected history to open the relocated result");
    };
    assert_eq!(moved.id, prepared.id);
    assert_eq!(moved.path, relocated.to_str().unwrap());
    assert_eq!(
        rebuild_saved(&source.sha256, &[], 1)["state"],
        "output_exists"
    );
    assert_eq!(fs::read(&relocated).unwrap(), image);
    assert!(!output.exists());

    // A separate matching file at the old path cannot stand in for the relocated copy.
    fs::write(&output, &image).unwrap();
    fs::remove_file(&relocated).unwrap();
    library.scan(&games).await.unwrap();
    assert!(matches!(
        reopen().await.unwrap(),
        RaPreparedCopyOpen::OutputMissing
    ));
    let before = library.library_overview().await.unwrap().revision;
    assert!(matches!(
        library
            .prepare_reviewed_nes_copy(
                &source.id,
                source.sha256.clone(),
                111,
                capture,
                &relocated.with_file_name("PREPARED.NES"),
            )
            .await
            .unwrap(),
        RaPreparation::DestinationRecorded { .. }
    ));
    assert!(!relocated.exists());
    let stale_sha256 = "0".repeat(64);
    let stale = rebuild_saved(&stale_sha256, &[], 1);
    assert!(
        stale["error"]["message"]
            .as_str()
            .unwrap()
            .contains("selected source has changed")
    );
    assert!(!relocated.exists());
    let conflicting_patches = Command::new(env!("CARGO_BIN_EXE_raden"))
        .current_dir(root)
        .args([
            "--data-dir",
            "workspace",
            "prepared-copy-history",
            &source.id,
            "rebuild",
            output_text,
            "--source-sha256",
            &source.sha256,
            "--ips-patch",
            "held.ips",
            "--catalog-patch",
        ])
        .output()
        .unwrap();
    assert_eq!(conflicting_patches.status.code(), Some(2));
    assert!(!relocated.exists());
    let limited = rebuild_saved(&source.sha256, &["--ra-source-mib", "1"], 1);
    assert_eq!(limited["state"], "copy_rejected");
    assert_eq!(limited["reason"]["reason"]["kind"], "resourceLimit");
    assert_eq!(limited["reason"]["reason"]["resource"], "sourceBytes");
    assert!(!relocated.exists());
    let rebuilt = rebuild_saved(&source.sha256, &[], 0);
    assert_eq!(rebuilt["copy"]["output"], relocated.to_str().unwrap());
    assert_eq!(library.library_overview().await.unwrap().revision, before);
    let limited = open_saved(&["--ra-source-mib", "1"], 1);
    assert_eq!(limited["state"], "read_limit_exceeded");
    assert!(
        open_error(&source.sha256, &["--ra-source-mib", "1"])
            .contains("read limit prevented verification")
    );
    assert!(open_error(&stale_sha256, &[]).contains("source fingerprint from history"));
    assert_eq!(library.library_overview().await.unwrap().revision, before);
    let recovered = open_saved(&[], 0);
    assert_eq!(recovered["state"], "opened");
    assert_eq!(recovered["entry"]["id"], prepared.id);
    assert_eq!(recovered["entry"]["path"], relocated.to_str().unwrap());
    assert_eq!(recovered["entry"]["availability"], "present");
    assert_eq!(fs::read(&output).unwrap(), image);
    assert_eq!(fs::read(&relocated).unwrap(), image);
    assert_eq!(fs::read(original).unwrap(), image);
    assert_eq!(fs::read(&receipt).unwrap(), receipt_bytes);

    let after_open = library.library_overview().await.unwrap().revision;
    image[16] = 1;
    fs::write(&relocated, &image).unwrap();
    assert_eq!(open_saved(&[], 1)["state"], "output_changed");
    assert_eq!(
        library.library_overview().await.unwrap().revision,
        after_open
    );
    assert_eq!(fs::read(&relocated).unwrap(), image);

    // The same inventory row can later record different bytes at its path.
    library.scan(&games).await.unwrap();
    fs::remove_file(&relocated).unwrap();
    library.scan(&games).await.unwrap();
    let after_scan = library.library_overview().await.unwrap().revision;
    let changed = status(output_text);
    assert_eq!(changed["registeredCopy"]["copyId"], prepared.id);
    assert_eq!(
        changed["registeredCopy"]["lastRecordedAvailability"],
        "missing"
    );
    assert_eq!(
        changed["registeredCopy"]["storedFingerprintMatchesReceipt"],
        false
    );
    let status_text = Command::new(env!("CARGO_BIN_EXE_raden"))
        .current_dir(root)
        .args([
            "--data-dir",
            "workspace",
            "prepared-copy-history",
            &source.id,
            "status",
            output_text,
        ])
        .output()
        .unwrap();
    assert!(status_text.status.success());
    let status_text = String::from_utf8(status_text.stdout).unwrap();
    assert!(status_text.contains("stored fingerprint differs from the receipt"));
    assert!(!status_text.contains("run raden relink-cartridge"));
    assert_eq!(
        library.library_overview().await.unwrap().revision,
        after_scan
    );
    assert_eq!(fs::read(&receipt).unwrap(), receipt_bytes);
    assert_eq!(fs::read(adjacent_save).unwrap(), b"original cartridge save");
}
