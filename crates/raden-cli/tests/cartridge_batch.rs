use serde_json::{Value, json};
use std::{fs, process::Command};

#[test]
fn resumes_a_partial_checkpoint_without_replacing_an_unrecorded_output() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    for dir in ["games", "output", "other"] {
        fs::create_dir(root.join(dir)).unwrap();
    }
    let mut cartridge = vec![0_u8; 16 + 16_384];
    cartridge[..5].copy_from_slice(b"NES\x1a\x01");
    fs::write(root.join("games/game.nes"), &cartridge).unwrap();
    let workspace = root.join("data");
    let run = |directory: &std::path::Path, args: &[&str], expected| {
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(directory)
            .arg("--data-dir")
            .arg(&workspace)
            .arg("--json")
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(expected), "{args:?} {output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    let inspect = |checkpoint: &str, expected| {
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(root)
            .args([
                "--data-dir",
                "unused-review",
                "--json",
                "verify-prepared-batch",
            ])
            .args(["request.json", checkpoint, "--from-checkpoint"])
            .output()
            .unwrap();
        assert_eq!(
            output.status.code(),
            Some(expected),
            "{checkpoint} {output:?}"
        );
        assert!(!root.join("unused-review").exists());
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    run(root, &["scan", "games"], 0);
    let library = run(root, &["library"], 0);
    let copy = &library["entries"][0];
    let listing = json!({
        "formatVersion": 1, "systemId": 7, "pageGameId": 100,
        "sourceUrl": "https://retroachievements.org/game/100/hashes",
        "title": "Synthetic cartridge", "capturedAt": "2026-01-01T00:00:00Z",
        "listedHashCount": 1,
        "hashes": [{"md5": "ce338fe6899778aacfc28414f2d9498b", "labels": ["synthetic"]}]
    });
    fs::write(root.join("hashes.json"), listing.to_string()).unwrap();
    run(root, &["import-ra-capture", "hashes.json"], 0);
    let saved_inventory = run(root, &["library"], 0);
    let paths = [
        "output/kept.nes",
        "output/occupied.nes",
        "output/missing.nes",
    ];
    let request = paths.map(
        |output| json!({"copyId": copy["id"], "systemId": 7, "pageGameId": 100, "output": output}),
    );
    let request = serde_json::to_string(&request).unwrap();
    let request_path = root.join("request.json");
    fs::write(&request_path, &request).unwrap();
    let conflicting = run(
        root,
        &["prepare-ra-batch", "request.json", "--checkpoint", paths[0]],
        1,
    );
    assert_eq!(conflicting["error"]["code"], "invalid_stored_data");
    assert!(paths.iter().all(|path| !root.join(path).exists()));

    let full = run(
        root,
        &[
            "prepare-ra-batch",
            "request.json",
            "--checkpoint",
            "first.jsonl",
        ],
        0,
    );
    let complete = inspect("first.jsonl", 0);
    assert!(
        complete["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|item| { item["verification"]["state"] == "verified" })
    );
    let recorded = fs::read_to_string(root.join("first.jsonl")).unwrap();
    let lines = recorded.lines().collect::<Vec<_>>();
    assert_eq!(lines.len(), 4);
    let header: Value = serde_json::from_str(lines[0]).unwrap();
    let positional_header = json!([1, header["requestSha256"], header["itemCount"]]);
    let positional_item = json!([
        copy["id"], paths[0], "failed", null, null, null, "code", "message"
    ]);
    let torn = format!("{}\n{}\n{{\"copyId\":", lines[0], lines[1]);
    let torn_path = root.join("torn.jsonl");
    fs::write(&torn_path, &torn).unwrap();
    fs::write(root.join("malformed.jsonl"), format!("{torn}\n")).unwrap();
    fs::write(
        root.join("positional-header.jsonl"),
        format!("{positional_header}\n{}\n", lines[1]),
    )
    .unwrap();
    fs::write(
        root.join("positional-item.jsonl"),
        format!("{}\n{positional_item}\n", lines[0]),
    )
    .unwrap();
    fs::remove_file(root.join(paths[2])).unwrap();
    let newer = b"An unrecorded output must be kept";
    fs::write(root.join(paths[1]), newer).unwrap();
    let partial = inspect("torn.jsonl", 1);
    assert_eq!(partial["requestSha256"], full["requestSha256"]);
    assert_eq!(partial["items"][0]["verification"]["state"], "verified");
    assert_eq!(partial["items"][1]["state"], "not_recorded");
    assert_eq!(partial["items"][2]["state"], "not_recorded");
    let kept = root.join(paths[0]);
    fs::write(&kept, b"New content").unwrap();
    assert_eq!(
        inspect("torn.jsonl", 1)["items"][0]["verification"]["state"],
        "output_changed"
    );
    assert_eq!(fs::read(&kept).unwrap(), b"New content");
    fs::remove_file(&kept).unwrap();
    assert_eq!(
        inspect("torn.jsonl", 1)["items"][0]["verification"]["state"],
        "output_missing"
    );
    assert!(!kept.exists());
    fs::write(&kept, &cartridge).unwrap();
    let resume = [
        "prepare-ra-batch",
        "request.json",
        "--resume-checkpoint",
        "torn.jsonl",
        "--checkpoint",
        "next.jsonl",
    ];
    fs::write(&request_path, format!("{request} \n")).unwrap();
    assert_eq!(
        run(root, &resume, 1)["error"]["code"],
        "invalid_stored_data"
    );
    assert_eq!(
        inspect("torn.jsonl", 1)["error"]["code"],
        "invalid_stored_data"
    );
    fs::write(&request_path, &request).unwrap();
    for invalid in [
        "malformed.jsonl",
        "positional-header.jsonl",
        "positional-item.jsonl",
    ] {
        let mut malformed_resume = resume;
        malformed_resume[3] = invalid;
        assert_eq!(
            run(root, &malformed_resume, 1)["error"]["code"],
            "invalid_stored_data"
        );
    }
    let absolute_resume = [
        resume[0],
        request_path.to_str().unwrap(),
        resume[2],
        torn_path.to_str().unwrap(),
    ];
    assert_eq!(
        run(&root.join("other"), &absolute_resume, 1)["error"]["code"],
        "invalid_stored_data"
    );
    assert!(!root.join("next.jsonl").exists());
    assert!(!root.join(paths[2]).exists());

    let recovered = run(root, &resume, 1);
    assert_eq!(recovered["requestSha256"], full["requestSha256"]);
    assert_eq!(recovered["items"][0]["verification"]["state"], "verified");
    assert_eq!(
        recovered["items"][1]["preparation"]["state"],
        "output_exists"
    );
    assert_eq!(recovered["items"][2]["preparation"]["state"], "prepared");
    assert_eq!(fs::read(root.join(paths[1])).unwrap(), newer);
    assert_eq!(fs::read(root.join(paths[2])).unwrap(), cartridge);
    assert_eq!(fs::read_to_string(root.join("torn.jsonl")).unwrap(), torn);

    let after_resume = inspect("next.jsonl", 1);
    assert_eq!(after_resume["items"][1]["state"], "no_receipt");
    assert_eq!(
        after_resume["items"][2]["verification"]["state"],
        "verified"
    );
    let next = fs::read_to_string(root.join("next.jsonl")).unwrap();
    assert_eq!(next.lines().count(), 4);
    assert_eq!(
        run(root, &resume, 1)["error"]["code"],
        "backup_destination_in_use"
    );
    assert_eq!(fs::read_to_string(root.join("next.jsonl")).unwrap(), next);
    for (output_name, checkpoint_name) in [("variant.nes", "VARIANT.NES"), ("café.nes", "café.nes")]
    {
        fs::write(root.join("other").join(checkpoint_name), b"probe").unwrap();
        let aliases = root.join("other").join(output_name).exists();
        let variant_output = format!("output/{output_name}");
        let variant_checkpoint = format!("output/{checkpoint_name}");
        let variant_request = json!([{
            "copyId": copy["id"], "systemId": 7, "pageGameId": 100, "output": variant_output,
        }]);
        fs::write(root.join("variant.json"), variant_request.to_string()).unwrap();
        let result = run(
            root,
            &[
                "prepare-ra-batch",
                "variant.json",
                "--checkpoint",
                &variant_checkpoint,
            ],
            i32::from(aliases),
        );
        if aliases {
            assert_eq!(result["error"]["code"], "invalid_stored_data");
            assert!(!root.join(variant_output).exists());
            assert!(!root.join(variant_checkpoint).exists());
        } else {
            assert_eq!(result["items"][0]["preparation"]["state"], "prepared");
            assert_eq!(fs::read(root.join(variant_output)).unwrap(), cartridge);
            assert!(root.join(variant_checkpoint).is_file());
        }
    }
    let output_dir = fs::canonicalize(root.join("output")).unwrap();
    for (kind, name, error) in [
        (
            "overlong",
            format!("{}.nes", "a".repeat(256)),
            std::io::ErrorKind::InvalidFilename,
        ),
        (
            "nul",
            "nul\0name.nes".to_owned(),
            std::io::ErrorKind::InvalidInput,
        ),
    ] {
        if !fs::symlink_metadata(output_dir.join(&name))
            .is_err_and(|observed| observed.kind() == error)
        {
            continue;
        }
        let before = format!("output/{kind}-before.nes");
        let malformed = format!("output/{name}");
        let after = format!("output/{kind}-after.nes");
        let mixed = [&before, &malformed, &after].map(|output| {
            json!({"copyId": copy["id"], "systemId": 7, "pageGameId": 100, "output": output})
        });
        fs::write(root.join("mixed.json"), serde_json::to_vec(&mixed).unwrap()).unwrap();
        let checkpoint = format!("output/{kind}.jsonl");
        let mixed = run(
            root,
            &[
                "prepare-ra-batch",
                "mixed.json",
                "--checkpoint",
                &checkpoint,
            ],
            1,
        );
        assert_eq!(mixed["items"][0]["preparation"]["state"], "prepared");
        assert_eq!(mixed["items"][1]["state"], "failed");
        assert_eq!(mixed["items"][2]["preparation"]["state"], "prepared");
        assert_eq!(
            fs::read_to_string(root.join(checkpoint))
                .unwrap()
                .lines()
                .count(),
            4
        );
        assert_eq!(fs::read(root.join(before)).unwrap(), cartridge);
        assert_eq!(fs::read(root.join(after)).unwrap(), cartridge);
    }
    assert_eq!(fs::read(root.join("games/game.nes")).unwrap(), cartridge);
    assert_eq!(run(root, &["library"], 0), saved_inventory);
}

#[test]
fn retries_a_saved_batch_and_preserves_verified_and_changed_outputs() {
    let temp = tempfile::tempdir().unwrap();
    let directory = temp.path();
    fs::create_dir(directory.join("games")).unwrap();
    fs::create_dir(directory.join("output")).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink("output", directory.join("alias")).unwrap();
    #[cfg(unix)]
    let changed_path = "alias/changed.nes";
    #[cfg(not(unix))]
    let changed_path = "output/changed.nes";
    let mut cartridge = vec![0_u8; 16 + 2 * 1024 * 1024];
    cartridge[..5].copy_from_slice(b"NES\x1a\x80");
    fs::write(directory.join("games/game.nes"), &cartridge).unwrap();
    let run = |args: &[&str], expected| {
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(directory)
            .args(["--data-dir", "data", "--json"])
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(expected), "{args:?} {output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    let verify = |report: &str, flags: &[&str], expected| {
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(directory)
            .args(["--data-dir", "unused", "--json", "verify-prepared-batch"])
            .args(["request.json", report])
            .args(flags)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(expected), "{report} {output:?}");
        assert!(!directory.join("unused").exists());
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    run(&["scan", "games"], 0);
    let library = run(&["library"], 0);
    let copy = &library["entries"][0];
    let listing = json!({
        "formatVersion": 1, "systemId": 7, "pageGameId": 100,
        "sourceUrl": "https://retroachievements.org/game/100/hashes",
        "title": "Synthetic cartridge", "capturedAt": "2026-01-01T00:00:00Z",
        "listedHashCount": 1,
        "hashes": [{"md5": "b2d1236c286a3c0704224fe4105eca49", "labels": ["synthetic"]}]
    });
    fs::write(directory.join("hashes.json"), listing.to_string()).unwrap();
    run(&["import-ra-capture", "hashes.json"], 0);

    let request = [
        "output/kept.nes",
        changed_path,
        "later/unfinished.nes",
        "output/deleted.nes",
    ]
    .map(
        |output| json!({"copyId": copy["id"], "systemId": 7, "pageGameId": 100, "output": output}),
    );
    let request = serde_json::to_string(&request).unwrap();
    let request_path = directory.join("request.json");
    fs::write(&request_path, &request).unwrap();
    let prior = run(&["prepare-ra-batch", "request.json"], 1);
    assert_eq!(prior["items"][0]["preparation"]["state"], "prepared");
    assert_eq!(prior["items"][2]["state"], "failed");
    fs::write(directory.join("prior.json"), prior.to_string()).unwrap();

    fs::write(directory.join("output/changed.nes"), b"Newer user file").unwrap();
    fs::remove_file(directory.join("output/deleted.nes")).unwrap();
    fs::create_dir(directory.join("later")).unwrap();
    let reviewed = verify("prior.json", &[], 1);
    assert_eq!(reviewed["requestSha256"], prior["requestSha256"]);
    assert_eq!(reviewed["items"][0]["state"], "receipt_checked");
    assert_eq!(reviewed["items"][0]["verification"]["state"], "verified");
    assert_eq!(
        reviewed["items"][1]["verification"]["state"],
        "output_changed"
    );
    assert_eq!(reviewed["items"][2]["state"], "no_receipt");
    assert_eq!(
        reviewed["items"][3]["verification"]["state"],
        "output_missing"
    );
    assert_eq!(
        fs::read(directory.join("output/changed.nes")).unwrap(),
        b"Newer user file"
    );
    assert!(!directory.join("later/unfinished.nes").exists());
    assert!(!directory.join("output/deleted.nes").exists());
    assert_eq!(
        fs::read_to_string(directory.join("prior.json")).unwrap(),
        prior.to_string()
    );
    let retry = [
        "prepare-ra-batch",
        "request.json",
        "--retry-from",
        "prior.json",
    ];
    fs::write(&request_path, format!("{request}\n")).unwrap();
    assert_eq!(run(&retry, 1)["error"]["code"], "invalid_stored_data");
    assert_eq!(
        verify("prior.json", &[], 1)["error"]["code"],
        "invalid_stored_data"
    );
    assert!(!directory.join("later/unfinished.nes").exists());
    fs::write(&request_path, &request).unwrap();

    let mut unrelated = prior.clone();
    unrelated["items"][2]["output"] = json!("different.nes");
    fs::write(directory.join("incorrect.json"), unrelated.to_string()).unwrap();
    assert_eq!(
        verify("incorrect.json", &[], 1)["error"]["code"],
        "invalid_stored_data"
    );
    let unrelated = [
        "prepare-ra-batch",
        "request.json",
        "--retry-from",
        "incorrect.json",
    ];
    assert_eq!(run(&unrelated, 1)["error"]["code"], "invalid_stored_data");
    assert!(!directory.join("later/unfinished.nes").exists());

    let mut malformed = prior.clone();
    malformed["items"][3]["preparation"]["state"] = json!("preparxd");
    fs::write(directory.join("malformed.json"), malformed.to_string()).unwrap();
    let malformed = [
        "prepare-ra-batch",
        "request.json",
        "--retry-from",
        "malformed.json",
    ];
    assert_eq!(
        verify("malformed.json", &[], 1)["error"]["code"],
        "invalid_stored_data"
    );
    assert_eq!(run(&malformed, 1)["error"]["code"], "invalid_stored_data");
    assert!(!directory.join("later/unfinished.nes").exists());
    assert!(!directory.join("output/deleted.nes").exists());

    let mut contradictory = prior.clone();
    contradictory["items"][3]["state"] = json!("failed");
    fs::write(directory.join("malformed.json"), contradictory.to_string()).unwrap();
    assert_eq!(run(&malformed, 1)["error"]["code"], "invalid_stored_data");
    assert!(!directory.join("later/unfinished.nes").exists());
    assert!(!directory.join("output/deleted.nes").exists());

    let retried = run(&retry, 1);
    assert_eq!(prior["requestSha256"], retried["requestSha256"]);
    assert_eq!(
        retried["items"][0]["state"], "prior_output",
        "{}",
        retried["items"][0]
    );
    assert_eq!(retried["items"][0]["verification"]["state"], "verified");
    assert_eq!(
        retried["items"][0]["preparation"],
        prior["items"][0]["preparation"]
    );
    assert_eq!(
        retried["items"][1]["verification"]["state"],
        "output_changed"
    );
    assert_eq!(retried["items"][2]["preparation"]["state"], "prepared");
    assert_eq!(retried["items"][3]["preparation"]["state"], "prepared");
    assert_eq!(
        fs::read(directory.join("output/changed.nes")).unwrap(),
        b"Newer user file"
    );

    fs::write(directory.join("output/changed.nes"), &cartridge).unwrap();
    fs::write(directory.join("second.json"), retried.to_string()).unwrap();
    let retried = run(
        &[
            "prepare-ra-batch",
            "request.json",
            "--retry-from",
            "second.json",
            "--checkpoint",
            "complete.jsonl",
        ],
        0,
    );
    for item in retried["items"].as_array().unwrap() {
        assert_eq!(item["state"], "prior_output");
        assert_eq!(item["verification"]["state"], "verified");
    }

    fs::write(directory.join("complete.json"), retried.to_string()).unwrap();
    let reviewed = verify("complete.json", &[], 0);
    assert!(reviewed["items"].as_array().unwrap().iter().all(|item| {
        item["state"] == "receipt_checked" && item["verification"]["state"] == "verified"
    }));
    let limited = verify("complete.json", &["--ra-decoded-mib", "1"], 1);
    assert_eq!(
        limited["items"][0]["verification"]["state"],
        "unsupported_cartridge"
    );
    assert_eq!(
        limited["items"][0]["verification"]["reason"]["reason"],
        json!({"kind": "resourceLimit", "resource": "decodedBytes", "limit": "1048576"})
    );
    for prior in [
        ["--retry-from", "complete.json"],
        ["--resume-checkpoint", "complete.jsonl"],
    ] {
        let result = run(
            &[
                &["prepare-ra-batch", "request.json", "--ra-decoded-mib", "1"][..],
                &prior,
            ]
            .concat(),
            1,
        );
        assert_eq!(result["items"][0]["state"], "prior_output");
        assert_eq!(
            result["items"][0]["verification"],
            limited["items"][0]["verification"]
        );
        assert_eq!(
            result["items"][0]["preparation"],
            retried["items"][0]["preparation"]
        );
        assert_eq!(
            fs::read(directory.join("output/kept.nes")).unwrap(),
            cartridge
        );
    }
    fs::remove_file(directory.join("output/deleted.nes")).unwrap();
    let mut withdrawn = listing;
    withdrawn["capturedAt"] = json!("2026-01-02T00:00:00Z");
    withdrawn["listedHashCount"] = json!(0);
    withdrawn["hashes"] = json!([]);
    fs::write(directory.join("withdrawn.json"), withdrawn.to_string()).unwrap();
    run(&["import-ra-capture", "withdrawn.json"], 0);
    let refused = run(
        &[
            "prepare-ra-batch",
            "request.json",
            "--retry-from",
            "complete.json",
        ],
        1,
    );
    assert_eq!(
        refused["items"][3]["preparation"]["state"],
        "listing_unverified"
    );
    assert_eq!(
        refused["items"][3]["priorPreparation"],
        retried["items"][3]["preparation"]
    );
    fs::write(directory.join("output/deleted.nes"), &cartridge).unwrap();
    fs::write(directory.join("refused.json"), refused.to_string()).unwrap();
    let restored = run(
        &[
            "prepare-ra-batch",
            "request.json",
            "--retry-from",
            "refused.json",
        ],
        0,
    );
    assert_eq!(restored["items"][3]["verification"]["state"], "verified");

    #[cfg(unix)]
    {
        fs::create_dir(directory.join("different")).unwrap();
        fs::remove_file(directory.join("alias")).unwrap();
        std::os::unix::fs::symlink("different", directory.join("alias")).unwrap();
        let reviewed = verify("complete.json", &[], 1);
        assert_eq!(reviewed["items"][1]["state"], "failed");
        assert_eq!(reviewed["items"][1]["code"], "invalid_stored_data");
        assert_eq!(reviewed["items"][0]["verification"]["state"], "verified");
        let redirected = run(
            &[
                "prepare-ra-batch",
                "request.json",
                "--retry-from",
                "complete.json",
            ],
            1,
        );
        assert_eq!(redirected["items"][1]["state"], "failed");
        assert_eq!(
            redirected["items"][1]["priorPreparation"],
            retried["items"][1]["preparation"]
        );
        assert!(!directory.join("different/changed.nes").exists());
        assert_eq!(
            fs::read(directory.join("output/changed.nes")).unwrap(),
            cartridge
        );
        fs::remove_file(directory.join("alias")).unwrap();
        std::os::unix::fs::symlink("output", directory.join("alias")).unwrap();
    }

    let mut invalid_receipt = retried;
    invalid_receipt["items"][0]["preparation"]["copy"]["outputSha256"] = json!("invalid");
    fs::write(
        directory.join("invalid-receipt.json"),
        invalid_receipt.to_string(),
    )
    .unwrap();
    let reviewed = verify("invalid-receipt.json", &[], 1);
    assert_eq!(reviewed["items"][0]["state"], "failed");
    assert_eq!(reviewed["items"][0]["code"], "invalid_stored_data");
    assert_eq!(reviewed["items"][1]["verification"]["state"], "verified");
    let flagged = run(
        &[
            "prepare-ra-batch",
            "request.json",
            "--retry-from",
            "invalid-receipt.json",
        ],
        1,
    );
    assert_eq!(flagged["items"][0]["state"], "failed");
    assert_eq!(flagged["items"][0]["code"], "invalid_stored_data");
    assert_eq!(
        flagged["items"][0]["priorPreparation"],
        invalid_receipt["items"][0]["preparation"]
    );
    assert_eq!(flagged["items"][1]["verification"]["state"], "verified");
    assert_eq!(
        fs::read(directory.join("output/kept.nes")).unwrap(),
        cartridge
    );
    assert_eq!(
        fs::read(directory.join("games/game.nes")).unwrap(),
        cartridge
    );
}

#[test]
fn prepares_selected_items_in_order_and_preserves_files_when_some_items_fail() {
    let temp = tempfile::tempdir().unwrap();
    let workspace = temp.path();
    fs::create_dir(workspace.join("games")).unwrap();
    fs::create_dir(workspace.join("outputs")).unwrap();
    let mut cartridge = vec![0_u8; 16 + 16_384];
    cartridge[..5].copy_from_slice(b"NES\x1a\x01");
    fs::write(workspace.join("games/game.nes"), &cartridge).unwrap();
    fs::write(workspace.join("games/bad.zip"), b"PK\x03\x04bad archive").unwrap();
    let listed_hash = "ce338fe6899778aacfc28414f2d9498b";
    let other_hash = "c1f9bc122cb53b332a56cef79d4fd494";
    let second_listed_hash = "ef338fe6899778aacfc28414f2d9498b";
    let listing = json!({
        "formatVersion": 1, "systemId": 7, "pageGameId": 100,
        "sourceUrl": "https://retroachievements.org/game/100/hashes",
        "title": "Synthetic cartridge", "capturedAt": "2026-01-01T00:00:00Z",
        "listedHashCount": 2, "hashes": [
            {"md5": listed_hash, "labels": ["synthetic"]},
            {"md5": second_listed_hash, "labels": ["synthetic"]}
        ]
    });
    fs::write(workspace.join("hashes.json"), listing.to_string()).unwrap();
    let run = |args: &[&str], expected| {
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(workspace)
            .args(["--data-dir", "data", "--json"])
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(expected), "{args:?} {output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    run(&["scan", "games"], 0);
    let library = run(&["library"], 0);
    run(&["import-ra-capture", "hashes.json"], 0);
    let copy_id = |name| {
        library["entries"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["fileName"] == name)
            .unwrap()["id"]
            .as_str()
            .unwrap()
    };
    let item =
        |id, output| json!({"copyId": id, "systemId": 7, "pageGameId": 100, "output": output});
    let first = item(copy_id("game.nes"), "outputs/first.nes");
    let command = ["prepare-ra-batch", "request.json"];
    let request = workspace.join("request.json");
    fs::write(&request, Value::Array(vec![first.clone(); 33]).to_string()).unwrap();
    assert_eq!(run(&command, 1)["error"]["code"], "invalid_stored_data");
    let mut invalid = first.clone();
    invalid["catalogPatch"] = json!("unknown route");
    fs::write(&request, json!([first, invalid]).to_string()).unwrap();
    assert_eq!(run(&command, 1)["error"]["code"], "invalid_stored_data");
    let mut conflicting = first.clone();
    conflicting["catalogPatch"] = json!("unique");
    conflicting["bpsPatch"] = json!("translation.bps");
    fs::write(&request, json!([first, conflicting]).to_string()).unwrap();
    assert_eq!(run(&command, 1)["error"]["code"], "invalid_stored_data");
    let tuple = json!(["missing", 7, 100, "outputs/tuple.nes", null]);
    fs::write(&request, json!([first, tuple]).to_string()).unwrap();
    assert_eq!(run(&command, 1)["error"]["code"], "invalid_stored_data");
    let duplicate = first
        .to_string()
        .replacen('}', r#", "output":"outputs/duplicate.nes"}"#, 1);
    fs::write(&request, format!("[{first},{duplicate}]")).unwrap();
    assert_eq!(run(&command, 1)["error"]["code"], "invalid_stored_data");
    fs::write(&request, format!("[{first}]{}", " ".repeat(64 * 1024))).unwrap();
    assert_eq!(run(&command, 1)["error"]["code"], "invalid_stored_data");
    assert!(!workspace.join("outputs/first.nes").exists());

    let supported_files = json!({
        "formatVersion": 1, "gameId": 100,
        "sourceUrl": "https://retroachievements.org/API/API_GetGameHashes.php?i=100",
        "statusCode": 200, "receivedCount": 3, "capturedAt": "2026-01-01T00:00:00Z",
        "response": {"Results": [
            {
                "MD5": listed_hash, "Name": "Listed", "Labels": [],
                "PatchUrl": "https://raw.githubusercontent.com/RetroAchievements/RAPatches/main/NES/fixture.zip"
            },
            {
                "MD5": other_hash, "Name": "Other", "Labels": [],
                "PatchUrl": "https://raw.githubusercontent.com/RetroAchievements/RAPatches/main/NES/other.zip"
            },
            {
                "MD5": second_listed_hash, "Name": "Second listed", "Labels": [],
                "PatchUrl": "https://raw.githubusercontent.com/RetroAchievements/RAPatches/main/NES/second.zip"
            }
        ]}
    });
    fs::write(
        workspace.join("supported.json"),
        supported_files.to_string(),
    )
    .unwrap();
    run(&["import-ra-supported-files", "supported.json"], 0);
    let mut catalog = item(copy_id("game.nes"), "outputs/catalog.nes");
    catalog["catalogPatch"] = json!("unique");
    let mut selected = first.clone();
    selected["catalogPatch"] = json!({"targetRaHash": listed_hash});
    let mut unverified = item(copy_id("game.nes"), "outputs/unverified.nes");
    unverified["catalogPatch"] = json!({"targetRaHash": other_hash});
    fs::write(
        &request,
        json!([
            first,
            item(copy_id("bad.zip"), "outputs/bad.nes"),
            item(copy_id("game.nes"), "outputs/first.nes"),
            item(copy_id("game.nes"), "missing/child.nes"),
            catalog,
            selected,
            unverified,
            item(copy_id("game.nes"), "outputs/last.nes"),
        ])
        .to_string(),
    )
    .unwrap();
    let result = run(&command, 1);
    let items = result["items"].as_array().unwrap();
    assert_eq!(items.len(), 8);
    assert_eq!(items[0]["preparation"]["state"], "prepared");
    assert_eq!(items[1]["preparation"]["state"], "copy_rejected");
    assert_eq!(
        items[1]["preparation"]["reason"]["state"],
        "archive_rejected"
    );
    assert_eq!(
        items[1]["preparation"]["reason"]["reason"]["kind"],
        "corrupt"
    );
    assert_eq!(items[2]["preparation"]["state"], "output_exists");
    assert_eq!(items[3]["state"], "failed");
    assert_eq!(items[3]["code"], "filesystem_error");
    assert_eq!(items[4]["preparation"]["state"], "patch_selection_required");
    assert_eq!(
        items[4]["preparation"]["targetRaHashes"],
        json!([listed_hash, second_listed_hash])
    );
    assert_eq!(items[5]["preparation"]["state"], "output_exists");
    assert_eq!(items[6]["preparation"]["state"], "listing_unverified");
    assert_eq!(items[6]["preparation"]["raHash"], other_hash);
    assert_eq!(items[7]["preparation"]["state"], "prepared");

    let mut refreshed = listing;
    refreshed["capturedAt"] = json!("2026-01-02T00:00:00Z");
    refreshed["listedHashCount"] = json!(1);
    refreshed["hashes"] = json!([{"md5": "00000000000000000000000000000000", "labels": []}]);
    fs::write(workspace.join("hashes.json"), refreshed.to_string()).unwrap();
    run(&["import-ra-capture", "hashes.json"], 0);
    fs::write(&request, json!([catalog]).to_string()).unwrap();
    let unavailable = run(&command, 1);
    let preparation = &unavailable["items"][0]["preparation"];
    assert_eq!(preparation["state"], "patch_listings_unverified");
    assert_eq!(
        preparation["targetRaHashes"],
        json!([other_hash, listed_hash, second_listed_hash])
    );
    fs::write(
        workspace.join("receipt.json"),
        items[7]["preparation"].to_string(),
    )
    .unwrap();
    run(
        &["verify-prepared-copy", "receipt.json", "outputs/last.nes"],
        0,
    );
    for path in ["games/game.nes", "outputs/first.nes", "outputs/last.nes"] {
        assert_eq!(fs::read(workspace.join(path)).unwrap(), cartridge);
    }
    for path in [
        "outputs/bad.nes",
        "outputs/catalog.nes",
        "outputs/unverified.nes",
    ] {
        assert!(!workspace.join(path).exists(), "{path}");
    }
    assert_eq!(
        fs::read(workspace.join("games/bad.zip")).unwrap(),
        b"PK\x03\x04bad archive"
    );
}

#[test]
fn batches_and_resumes_local_ips_with_the_expected_source() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::create_dir(root.join("games")).unwrap();
    let mut source = vec![0_u8; 16 + 16_384];
    source[..5].copy_from_slice(b"NES\x1a\x01");
    let source_path = root.join("games/source.nes");
    fs::write(&source_path, &source).unwrap();
    let patch = b"PATCH\x00\x00\x10\x00\x01\x2aEOF";
    fs::write(root.join("local.ips"), patch).unwrap();
    let source_sha256 = "dc0d9711c5cbfa24c5fb8091cbbe4df8aeb732ecb57229999c9207fa2637f485";
    let run = |args: &[&str], expected| {
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(root)
            .args(["--data-dir", "workspace", "--json"])
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(expected), "{args:?} {output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };

    run(&["scan", "games"], 0);
    let library = run(&["library"], 0);
    let copy = &library["entries"][0]["id"];
    let listing = json!({
        "formatVersion": 1,
        "systemId": 7,
        "pageGameId": 111,
        "sourceUrl": "https://retroachievements.org/game/111/hashes",
        "title": "Synthetic cartridge",
        "capturedAt": "2026-01-01T00:00:00Z",
        "listedHashCount": 2,
        "hashes": [
            {"md5": "1fa1a68d91c777b236f25a4f5f5b6f8a", "labels": ["synthetic"]},
            {"md5": "a35f999ea2bf186f2591c0010cc02d78", "labels": []}
        ]
    });
    fs::write(root.join("listing.json"), listing.to_string()).unwrap();
    run(&["import-ra-capture", "listing.json"], 0);

    let item = |output, source_sha256| {
        json!({
            "copyId": copy,
            "systemId": 7,
            "pageGameId": 111,
            "output": output,
            "ipsPatch": {"path": "local.ips", "sourceSha256": source_sha256}
        })
    };
    let mut request = [
        item("prepared.nes", source_sha256.to_ascii_uppercase()),
        item("wrong.nes", "0".repeat(64)),
    ];
    fs::write(root.join("request.json"), json!(request).to_string()).unwrap();
    let report = run(
        &[
            "prepare-ra-batch",
            "request.json",
            "--checkpoint",
            "batch.jsonl",
        ],
        1,
    );
    let prepared = &report["items"][0]["preparation"]["copy"];
    assert_eq!(prepared["patch"]["format"], "ips");
    assert_eq!(prepared["patch"]["inputSha256"], source_sha256);
    assert_eq!(report["items"][1]["preparation"]["state"], "patch_rejected");
    let mut expected = source.clone();
    expected[16] = 42;
    assert_eq!(fs::read(root.join("prepared.nes")).unwrap(), expected);
    assert!(!root.join("wrong.nes").exists());

    let resumed = run(
        &[
            "prepare-ra-batch",
            "request.json",
            "--resume-checkpoint",
            "batch.jsonl",
        ],
        1,
    );
    assert_eq!(resumed["items"][0]["verification"]["state"], "verified");
    assert_eq!(resumed["items"][0]["preparation"]["copy"], prepared.clone());
    assert_eq!(
        resumed["items"][1]["preparation"]["state"],
        "patch_rejected"
    );

    // Both patched images are listed, so a valid new preparation cannot stand in for recovery.
    fs::remove_file(root.join("prepared.nes")).unwrap();
    fs::write(root.join("local.ips"), b"PATCH\x00\x00\x10\x00\x01\x2bEOF").unwrap();
    fs::write(root.join("report.json"), report.to_string()).unwrap();
    for (option, saved) in [
        ("--retry-from", "report.json"),
        ("--resume-checkpoint", "batch.jsonl"),
    ] {
        let refused = run(&["prepare-ra-batch", "request.json", option, saved], 1);
        assert_eq!(
            refused["items"][0]["preparation"]["state"],
            "patch_rejected"
        );
        assert_eq!(
            refused["items"][0]["priorPreparation"],
            report["items"][0]["preparation"]
        );
        assert!(!root.join("prepared.nes").exists());
    }

    fs::write(root.join("local.ips"), patch).unwrap();
    let mut wrong_version = report.clone();
    wrong_version["items"][0]["preparation"]["copy"]["outputSha256"] = "0".repeat(64).into();
    fs::write(root.join("wrong-version.json"), wrong_version.to_string()).unwrap();
    let refused = run(
        &[
            "prepare-ra-batch",
            "request.json",
            "--retry-from",
            "wrong-version.json",
        ],
        1,
    );
    assert_eq!(refused["items"][0]["state"], "failed");
    assert_eq!(refused["items"][0]["code"], "invalid_stored_data");
    assert!(!root.join("prepared.nes").exists());

    let rebuilt = run(
        &[
            "prepare-ra-batch",
            "request.json",
            "--retry-from",
            "report.json",
        ],
        1,
    );
    assert_eq!(rebuilt["items"][0]["preparation"]["state"], "prepared");
    assert_eq!(rebuilt["items"][0]["preparation"]["copy"], *prepared);
    assert_eq!(fs::read(root.join("prepared.nes")).unwrap(), expected);
    assert_eq!(fs::read(&source_path).unwrap(), source);

    let mut altered = report.clone();
    altered["items"][0]["preparation"]["copy"]["patch"]["inputSha256"] = "0".repeat(64).into();
    fs::write(root.join("altered.json"), altered.to_string()).unwrap();
    assert_eq!(
        run(
            &["verify-prepared-batch", "request.json", "altered.json"],
            1
        )["error"]["code"],
        "invalid_stored_data"
    );

    for (system, digest) in [(7, "bad"), (4, source_sha256)] {
        let mut invalid_request = request.clone();
        invalid_request[0]["systemId"] = system.into();
        invalid_request[0]["ipsPatch"]["sourceSha256"] = digest.into();
        fs::write(
            root.join("invalid.json"),
            json!(invalid_request).to_string(),
        )
        .unwrap();
        let mut invalid_report = run(&["prepare-ra-batch", "invalid.json"], 1);
        assert_ne!(
            invalid_report["items"][0]["preparation"]["state"],
            "prepared"
        );
        invalid_report["items"][0] = report["items"][0].clone();
        invalid_report["items"][0]["preparation"]["copy"]["systemId"] = system.into();
        invalid_report["items"][0]["preparation"]["copy"]["patch"]["inputSha256"] = digest.into();
        fs::write(root.join("invalid-result.json"), invalid_report.to_string()).unwrap();
        assert_eq!(
            run(
                &[
                    "verify-prepared-batch",
                    "invalid.json",
                    "invalid-result.json"
                ],
                1
            )["error"]["code"],
            "invalid_stored_data"
        );
    }

    let mut positional = request.clone();
    positional[0]["output"] = "positional.nes".into();
    positional[0]["ipsPatch"] = json!(["local.ips", source_sha256]);
    fs::write(root.join("positional.json"), json!(positional).to_string()).unwrap();
    assert_eq!(
        run(&["prepare-ra-batch", "positional.json"], 1)["error"]["code"],
        "invalid_stored_data"
    );
    assert!(!root.join("positional.nes").exists());

    request[0]["output"] = "untouched.nes".into();
    request[1]["bpsPatch"] = "conflict.bps".into();
    fs::write(root.join("conflict.json"), json!(request).to_string()).unwrap();
    assert_eq!(
        run(&["prepare-ra-batch", "conflict.json"], 1)["error"]["code"],
        "invalid_stored_data"
    );
    assert!(!root.join("untouched.nes").exists());
    assert!(!root.join("wrong.nes").exists());
    assert_eq!(fs::read(root.join("prepared.nes")).unwrap(), expected);
    assert_eq!(fs::read(source_path).unwrap(), source);
    assert_eq!(fs::read(root.join("local.ips")).unwrap(), patch);
}
