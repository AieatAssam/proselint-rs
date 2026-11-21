use serde_json::Value;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

static NEXT_DIR: AtomicUsize = AtomicUsize::new(0);

struct Workspace(PathBuf);

impl Workspace {
    fn new(config: &str) -> Self {
        let serial = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "proselint-rs-audit-regressions-{}-{serial}",
            std::process::id()
        ));
        fs::create_dir_all(path.join("home")).expect("create isolated workspace");
        fs::write(path.join("config.json"), config).expect("write config");
        Self(path)
    }

    fn run(&self, args: &[&str], stdin: &[u8]) -> Output {
        let mut child = Command::new(env!("CARGO_BIN_EXE_proselint-rs"))
            .current_dir(&self.0)
            .env("HOME", self.0.join("home"))
            .env_remove("XDG_CONFIG_HOME")
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("run native CLI");
        child.stdin.take().unwrap().write_all(stdin).unwrap();
        child.wait_with_output().expect("wait for native CLI")
    }

    fn check_json(&self, args: &[&str], stdin: &[u8]) -> (Option<i32>, Value) {
        let mut full = vec!["check", "--config", "config.json", "-o", "json"];
        full.extend_from_slice(args);
        let output = self.run(&full, stdin);
        let value = serde_json::from_slice(&output.stdout)
            .unwrap_or_else(|_| panic!("stdout: {:?} stderr: {:?}", output.stdout, output.stderr));
        (output.status.code(), value)
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn check_paths(result: &Value) -> Vec<String> {
    result["diagnostics"]
        .as_array()
        .unwrap_or_else(|| panic!("no diagnostics: {result}"))
        .iter()
        .map(|diagnostic| diagnostic["check_path"].as_str().unwrap().to_owned())
        .collect()
}

fn stdin_paths(config: &str, text: &str) -> Vec<String> {
    let (_, value) = Workspace::new(config).check_json(&[], text.as_bytes());
    check_paths(&value["result"]["<stdin>"])
}

#[test]
fn group_key_enables_every_check_under_it() {
    let paths = stdin_paths(
        r#"{"max_errors":1000,"checks":{"misc":true}}"#,
        "But I went home.\n",
    );
    assert_eq!(paths, ["misc.but"]);
}

#[test]
fn nested_group_key_enables_its_subtree() {
    let paths = stdin_paths(
        r#"{"max_errors":1000,"checks":{"typography":{"punctuation":true}}}"#,
        "Wow!!! That is so cool!!!!\n",
    );
    assert!(paths.contains(&"typography.punctuation.hyperbole".to_owned()));
    assert!(paths.contains(&"typography.punctuation.exclamation".to_owned()));
}

#[test]
fn misc_illogic_enables_its_children() {
    let mut paths = stdin_paths(
        r#"{"max_errors":1000,"checks":{"misc":{"illogic":true}}}"#,
        "I could care less. To coin a phrase from him, without your collusion.\n",
    );
    paths.sort();
    paths.dedup();
    assert_eq!(
        paths,
        [
            "misc.illogic",
            "misc.illogic.coin",
            "misc.illogic.collusion"
        ]
    );
}

#[test]
fn preferred_forms_applies_max_errors_in_registration_order() {
    let workspace =
        Workspace::new(r#"{"max_errors":1,"checks":{"misc":{"preferred_forms":true}}}"#);
    let (code, value) = workspace.check_json(&[], b"Meantime, imprimature");

    assert_eq!(code, Some(1));
    let diagnostics = value["result"]["<stdin>"]["diagnostics"]
        .as_array()
        .unwrap();
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0]["check_path"], "misc.preferred_forms");
    assert_eq!(diagnostics[0]["span"][0], 11);
    assert_eq!(diagnostics[0]["replacements"], "imprimatur");
}

#[test]
fn unknown_check_keys_are_ignored() {
    let (code, value) = Workspace::new(r#"{"max_errors":1000,"checks":{"unknown_foo":true}}"#)
        .check_json(&[], b"But I went home.\n");
    assert_eq!(code, Some(0));
    assert_eq!(
        check_paths(&value["result"]["<stdin>"]),
        Vec::<String>::new()
    );
}

#[test]
fn dump_config_default_round_trips_as_a_config() {
    let workspace = Workspace::new("{}");
    let dumped = workspace.run(&["dump-config", "--default"], b"");
    assert_eq!(dumped.status.code(), Some(0));
    fs::write(workspace.0.join("config.json"), &dumped.stdout).unwrap();
    let explicit = workspace.run(
        &["check", "--config", "config.json", "--demo", "-o", "json"],
        b"",
    );
    let implicit = workspace.run(&["check", "--demo", "-o", "json"], b"");
    assert_eq!(explicit.status.code(), Some(1), "{:?}", explicit.stderr);
    assert_eq!(explicit.stdout, implicit.stdout);
}

#[test]
fn per_file_override_is_merged_after_global_keys() {
    // Python: `global | override` keeps `misc` first, so it still decides `misc.but`.
    let workspace = Workspace::new(
        r#"{"max_errors":1000,"checks":{"misc":true},"per_file_checks":{"*.md":{"misc":{"but":false}}}}"#,
    );
    fs::write(workspace.0.join("x.md"), "But I went home.\n").unwrap();
    let (code, value) = workspace.check_json(&["x.md"], b"");
    assert_eq!(code, Some(1));
    let result = value["result"]
        .as_object()
        .unwrap()
        .values()
        .next()
        .unwrap();
    assert_eq!(check_paths(result), ["misc.but"]);
}

#[test]
fn fast_check_reports_surrogateescape_error_for_invalid_utf8_stdin() {
    let workspace = Workspace::new(r#"{"max_errors":1000,"checks":{"misc":{"but":true}}}"#);
    let (code, value) = workspace.check_json(&[], b"\xffBut x");
    assert_eq!(code, Some(0));
    assert_eq!(
        value["result"]["<stdin>"]["error"],
        serde_json::json!({
            "code": -31999,
            "data": "UnicodeEncodeError",
            "message": "'utf-8' codec can't encode character '\\udcff' in position 1: surrogates not allowed"
        })
    );

    let output = workspace.run(&["check", "--config", "config.json"], b"\xffBut x");
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stdout.is_empty());
    assert_eq!(
        output.stderr,
        b"Error encountered while linting <stdin>: 'utf-8' codec can't encode character '\\udcff' in position 1: surrogates not allowed\n"
    );
}

#[test]
fn invalid_max_errors_is_a_per_file_error_in_text_formats() {
    let workspace = Workspace::new(r#"{"max_errors":-1}"#);
    for format in ["full", "compact"] {
        let output = workspace.run(
            &["check", "--config", "config.json", "-o", format],
            b"But x",
        );
        assert_eq!(output.status.code(), Some(0), "{format}");
        assert!(output.stdout.is_empty(), "{format}: {:?}", output.stdout);
        assert_eq!(
            output.stderr,
            b"Error encountered while linting <stdin>: Stop argument for islice() must be None or an integer: 0 <= x <= sys.maxsize.\n",
            "{format}"
        );
    }
    let (code, value) = workspace.check_json(&[], b"But x");
    assert_eq!(code, Some(0));
    assert_eq!(value["result"]["<stdin>"]["error"]["data"], "ValueError");
}

#[test]
fn dump_config_json_reports_invalid_json_envelope() {
    let workspace = Workspace::new("{");
    let output = workspace.run(
        &["dump-config", "-o", "json", "--config", "config.json"],
        b"",
    );
    assert_eq!(output.status.code(), Some(4));
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        value,
        serde_json::json!({"error":{
            "code": -31999,
            "data": "JSONDecodeError",
            "message": "Expecting property name enclosed in double quotes: line 1 column 2 (char 1)"
        }})
    );
}

#[test]
fn dump_config_accepts_configs_nested_past_serde_default_depth() {
    let depth = 200;
    let config = format!(
        r#"{{"checks":{}true{}}}"#,
        r#"{"a":"#.repeat(depth),
        "}".repeat(depth)
    );
    let workspace = Workspace::new(&config);
    let output = workspace.run(
        &["dump-config", "-o", "json", "--config", "config.json"],
        b"",
    );
    assert_eq!(output.status.code(), Some(0), "{:?}", output.stderr);
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    let key = vec!["a"; depth].join(".");
    assert_eq!(value["checks"][key.as_str()], true);
}

#[test]
fn pathological_per_file_pattern_matches_quickly() {
    let pattern = format!("{}b.txt", "*a".repeat(30));
    let workspace = Workspace::new(&format!(
        r#"{{"max_errors":1000,"checks":{{}},"per_file_checks":{{"{pattern}":{{"misc":true}}}}}}"#
    ));
    let name = format!("{}.txt", "a".repeat(200));
    fs::write(workspace.0.join(&name), "But I went home.\n").unwrap();
    let started = Instant::now();
    let (code, _) = workspace.check_json(&[&name], b"");
    assert_eq!(code, Some(0));
    assert!(started.elapsed() < Duration::from_secs(10));
}
