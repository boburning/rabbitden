use serde_json::{Value, json};
use std::{fs, process::Command};
use tempfile::TempDir;

#[test]
fn replays_a_legitimate_transition_and_an_initial_true_counterexample() {
    let temp = TempDir::new().unwrap();
    let run = |fixture: Value, expected| {
        fs::write(temp.path().join("fixture.json"), fixture.to_string()).unwrap();
        run_cli(&temp, expected).unwrap()
    };
    fs::write(temp.path().join("trigger.txt"), "0xH1000=1\r\n").unwrap();
    let expected = json!({ "state": "trigger_on_frame", "frame": 3 });
    let input = json!({
        "version": 1,
        "memoryStart": 4096,
        "framesHex": ["01", "00", "01"],
        "expectation": expected
    });
    let passed = run(input.clone(), 0);
    assert_eq!(passed["status"], "pass");
    assert_eq!(passed["evidenceKind"], "synthetic_fixture");
    assert_eq!(passed["engineVersion"], "12.5.0");
    assert_eq!(passed["trigger"], "0xH1000=1");
    assert_eq!(
        passed["observation"],
        json!({"state":"triggered","frame":3})
    );
    assert_eq!(passed["expectation"], expected);
    assert_eq!(passed["frameCount"], 3);
    assert_eq!(passed["memoryStart"], 4096);

    let mut wrong_expectation = input;
    wrong_expectation["expectation"] = json!({"state":"no_trigger"});
    let failed = run(wrong_expectation, 1);
    assert_eq!(failed["status"], "fail");
    assert_eq!(failed["observation"], passed["observation"]);
    assert_eq!(failed["triggerSha256"], passed["triggerSha256"]);
    assert_ne!(failed["fixtureSha256"], passed["fixtureSha256"]);

    let counterexample = run(
        json!({
            "version": 1, "memoryStart": 4096, "framesHex": ["01", "01", "01"],
            "expectation": {"state":"no_trigger"}
        }),
        0,
    );
    assert_eq!(counterexample["status"], "pass");
    assert_eq!(counterexample["observation"], json!({"state":"no_trigger"}));
    assert!(!temp.path().join("must-not-exist").exists());
}

#[test]
fn refuses_to_infer_missing_memory_and_reports_unparsed_definitions_as_not_run() {
    let temp = TempDir::new().unwrap();
    fs::write(temp.path().join("trigger.txt"), "0x 1000=256").unwrap();
    let mut fixture = json!({
        "version": 1, "memoryStart": 4096, "framesHex": ["00","00"],
        "expectation": {"state":"no_trigger"}
    });
    let run = |fixture: &Value, expected| {
        fs::write(temp.path().join("fixture.json"), fixture.to_string()).unwrap();
        run_cli(&temp, expected).unwrap()
    };
    let absent = run(&fixture, 1);
    assert_eq!(absent["status"], "unsupported");
    assert_eq!(
        absent["observation"],
        json!({"state":"missing_memory","frame":1,"address":4096,"width":2})
    );
    fixture["framesHex"] = json!(["0000", "0001"]);
    fixture["expectation"] = json!({"state":"trigger_on_frame","frame":2});
    let wider = run(&fixture, 0);
    assert_eq!(wider["status"], "pass");
    assert_eq!(wider["observation"], json!({"state":"triggered","frame":2}));

    fixture["memoryStart"] = json!(4294967295_u32);
    assert_eq!(run(&fixture, 1)["error"]["code"], "invalid_studio_project");
    fixture["memoryStart"] = json!(4096);
    fixture["framesHex"] = json!(["0000", "zzzz"]);
    assert_eq!(run(&fixture, 1)["error"]["code"], "invalid_studio_project");

    fixture["framesHex"] = json!(["0000", "0001"]);
    fs::write(temp.path().join("trigger.txt"), "0xH1000=1 trailing").unwrap();
    let syntax = run(&fixture, 1);
    assert_eq!(syntax["status"], "not_run");
    assert_eq!(syntax["observation"]["state"], "syntax_error");
    fs::write(temp.path().join("trigger.txt"), "H").unwrap();
    assert_eq!(run(&fixture, 1)["observation"]["state"], "syntax_error");

    fixture["expectation"] = json!({"state":"no_trigger"});
    fs::write(temp.path().join("trigger.txt"), "@legacy=1").unwrap();
    let function = run(&fixture, 1);
    assert_eq!(function["status"], "unsupported");
    assert_eq!(
        function["observation"],
        json!({"state":"unsupported_function"})
    );
    fs::write(
        temp.path().join("trigger.txt"),
        "A:@legacy_B:@another_0xH1000=1",
    )
    .unwrap();
    let modifiers = run(&fixture, 1);
    assert_eq!(modifiers["status"], "unsupported");
    assert_eq!(modifiers["observation"], function["observation"]);
    let checked = Command::new(env!("CARGO_BIN_EXE_raden"))
        .current_dir(temp.path())
        .args([
            "--json",
            "studio-projects",
            "validate-trigger",
            "trigger.txt",
        ])
        .output()
        .unwrap();
    assert_eq!(checked.status.code(), Some(1));
    let preflight: Value = serde_json::from_slice(&checked.stdout).unwrap();
    assert_eq!(preflight["state"], "validation_finding");
    assert_eq!(
        preflight["message"],
        "Legacy function operands are unsupported"
    );
    assert!(!temp.path().join("must-not-exist").exists());
}

fn run_cli(temp: &TempDir, expected: i32) -> Result<Value, Box<dyn std::error::Error>> {
    let result = Command::new(env!("CARGO_BIN_EXE_raden"))
        .current_dir(temp.path())
        .args([
            "--data-dir",
            "must-not-exist",
            "--json",
            "studio-projects",
            "replay-trigger",
            "trigger.txt",
            "fixture.json",
        ])
        .output()?;
    assert_eq!(result.status.code(), Some(expected), "{result:?}");
    Ok(serde_json::from_slice(&result.stdout)?)
}
