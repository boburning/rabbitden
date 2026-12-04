use serde_json::Value;
use std::{fs, process::Command};

#[test]
fn a_32_mib_gba_can_be_checked_after_an_explicit_resource_retry() {
    let temp = tempfile::tempdir().unwrap();
    let originals = temp.path().join("originals");
    fs::create_dir(&originals).unwrap();
    let mut image = vec![0; 32 * 1024 * 1024];
    image[0xb2] = 0x96;
    *image.last_mut().unwrap() = 0x37;
    let file = originals.join("fixture.gba");
    fs::write(&file, &image).unwrap();
    let run = |arguments: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(temp.path())
            .args(["--data-dir", "workspace", "--json"])
            .args(arguments)
            .output()
            .unwrap();
        assert!(output.status.success(), "{arguments:?}: {output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    run(&["scan", "originals"]);
    let inventory = run(&["library"]);
    let copy = inventory["entries"][0]["id"].as_str().unwrap();
    for (option, resource) in [
        ("--ra-source-mib", "sourceBytes"),
        ("--ra-decoded-mib", "decodedBytes"),
    ] {
        let limited = run(&["probe-ra-hash", copy, "--system-id", "5", option, "16"]);
        assert_eq!(limited["result"]["state"], "archive_rejected");
        assert_eq!(limited["result"]["reason"]["kind"], "resourceLimit");
        assert_eq!(limited["result"]["reason"]["resource"], resource);
        assert_eq!(limited["result"]["reason"]["limit"], "16777216");
    }
    for extra in [
        &[][..],
        &["--ra-source-mib", "33", "--ra-decoded-mib", "32"][..],
    ] {
        let mut arguments = vec!["probe-ra-hash", copy, "--system-id", "5"];
        arguments.extend_from_slice(extra);
        let checked = run(&arguments);
        assert_eq!(checked["result"]["state"], "computed");
        assert_eq!(
            checked["result"]["raHash"],
            "f4100c4d4b16641d534537c74c9cae52"
        );
        assert_eq!(
            checked["result"]["fileSha256"],
            inventory["entries"][0]["sha256"]
        );
        assert_eq!(checked["result"]["readerVersion"], "2");
        assert_eq!(checked["result"]["validatorVersion"], "2");
    }
    assert_eq!(fs::read(file).unwrap(), image);
}
