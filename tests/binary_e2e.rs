//! Binary-level end-to-end tests (bead bf-46x).
//!
//! These tests invoke the *compiled* `claude-print` binary as a subprocess,
//! using `mock-claude` (a bin of this package, linked by the same build) as
//! the claude backend.
//! Every invocation pins `--claude-binary` to the mock-claude path, so no real
//! Anthropic credentials are required and the suite is fully hermetic.
//!
//! They exercise the externally observable contract — exit codes, stdout/stderr
//! shape — that the library-level unit tests (which call `emit_success` /
//! `emit_error` directly) cannot reach:
//!
//!   * **AS-1** — default text mode: exit 0, non-empty text on stdout, NOT JSON.
//!   * **AS-2** — `--output-format json`: exit 0, a single-line `result` object
//!     with `subtype="success"`, `is_error=false`, non-empty `result`,
//!     `claude_version`, and a `usage` object.
//!   * **AS-5** — missing claude binary: exit 2, human-readable stderr naming the
//!     missing binary (text mode); in json mode a `result` object with
//!     `is_error=true` on stdout.
//!   * **AS-6** — `--verbose`: emits `[claude-print <ms>ms]` timing traces to
//!     stderr that the same run without `--verbose` does not, and the two
//!     stderrs differ.
//!   * **stream-json** — every stdout line is valid JSON.
//!   * **no prompt** — stdin /dev/null and no positional arg → exit 4.
//!   * **--version** — exit 0, output names `claude-print` and `wrapping`.

use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime};
use tempfile::TempDir;

/// A captured subprocess outcome: exit code (or `None` if killed on timeout),
/// and decoded stdout/stderr.
#[derive(Debug)]
struct Outcome {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

/// Locate a workspace bin built alongside this test binary.
///
/// Test binaries live at `target/<profile>/deps/`; named workspace bins live at
/// `target/<profile>/`. Same resolution strategy as `tests/stream_json_incremental.rs`,
/// `tests/watchdog.rs`, and `tests/pty_integration.rs`. `mock-claude` is a bin
/// target of this package, so any `cargo test` run — plain or filtered — links
/// it into `target/<profile>/` next to the test binaries (claudepr-2c965921).
fn workspace_bin(name: &str) -> std::path::PathBuf {
    let exe = std::env::current_exe().expect("current_exe");
    let profile_dir = exe
        .parent()
        .and_then(|p| p.parent())
        .expect("test binary must live under target/<profile>/deps/");
    profile_dir.join(name)
}

/// Build a `claude-print` Command pre-wired to use mock-claude as the backend.
fn claude_print() -> Command {
    let bin = workspace_bin("claude-print");
    let mock = workspace_bin("mock-claude");
    assert!(
        bin.exists(),
        "claude-print binary missing at {}; run `cargo build`",
        bin.display()
    );
    assert!(
        mock.exists(),
        "mock-claude binary missing at {}; run `cargo build`",
        mock.display()
    );
    let mut cmd = Command::new(&bin);
    cmd.arg("--claude-binary").arg(&mock);
    cmd
}

/// Run `cmd` to completion, decoding stdout/stderr as UTF-8. If the child has
/// not exited before `budget` elapses it is killed and the test fails — this
/// keeps a wedged mock-claude from hanging the whole `cargo test` run.
fn run(cmd: &mut Command, budget: Duration) -> Outcome {
    run_with(cmd, budget, Stdio::null(), None)
}

/// Run `cmd` with an explicit stdin and/or an extra env override.
fn run_with(
    cmd: &mut Command,
    budget: Duration,
    stdin: Stdio,
    env: Option<(&str, &str)>,
) -> Outcome {
    if let Some((k, v)) = env {
        cmd.env(k, v);
    }
    cmd.stdin(stdin)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let start = Instant::now();
    let mut child = cmd
        .spawn()
        .unwrap_or_else(|e| panic!("failed to spawn claude-print: {e}"));

    let deadline = start + budget;
    let code = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.code(),
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    panic!("claude-print did not exit within {:?}", budget);
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            // Reaping error: treat as killed.
            Err(_) => break None,
        }
    };

    let output = child
        .wait_with_output()
        .expect("wait_with_output after try_wait");
    // If the child already exited, wait_with_output still returns its captured
    // pipes. code from try_wait is authoritative.
    Outcome {
        code: code.or(output.status.code()),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

/// Per-session wall-clock budget. mock-claude responds within ~2s (it spends a
/// brief beat in startup/PTY detection before firing Stop); 30s is a generous
/// ceiling that still fails fast on a wedge.
const BUDGET: Duration = Duration::from_secs(30);

#[test]
fn caller_settings_merge_and_weft_argv_reach_one_child_settings_file() {
    let dir = tempfile::tempdir().unwrap();
    let settings = dir.path().join("caller.json");
    std::fs::write(
        &settings,
        r#"{"permissions":{"allow":["Read(./safe/**)"],"deny":["Read(~/.config/**)"]},"model":"sonnet"}"#,
    )
    .unwrap();

    for equals_form in [false, true] {
        let recorded_settings = dir.path().join(format!("merged-{equals_form}.json"));
        let recorded_args = dir.path().join(format!("args-{equals_form}"));
        let mut cmd = claude_print();
        cmd.current_dir(dir.path())
            .env("HOME", dir.path())
            .env("XDG_CONFIG_HOME", dir.path())
            .env("MOCK_RECORD_SETTINGS", &recorded_settings)
            .env("MOCK_RECORD_ARGS", &recorded_args)
            .args(["--max-turns", "8", "--output-format", "stream-json"]);
        if equals_form {
            cmd.arg(format!("--settings={}", settings.display()));
        } else {
            cmd.arg("--settings").arg(&settings);
        }
        cmd.args(["--allowedTools", "Read,Grep,Glob", "reply pong"]);
        let out = run(&mut cmd, BUDGET);
        assert_eq!(out.code, Some(0), "Weft argv failed: {out:?}");
        let merged: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&recorded_settings).unwrap()).unwrap();
        assert_eq!(merged["permissions"]["deny"][0], "Read(~/.config/**)");
        assert_eq!(merged["permissions"]["allow"][0], "Read(./safe/**)");
        assert_eq!(merged["model"], "sonnet");
        for event in ["Stop", "UserPromptSubmit"] {
            assert_eq!(merged["hooks"][event][0]["hooks"][0]["type"], "command");
        }
        let args: Vec<_> = std::fs::read(&recorded_args)
            .unwrap()
            .split(|byte| *byte == 0)
            .filter(|arg| !arg.is_empty())
            .map(|arg| String::from_utf8_lossy(arg).into_owned())
            .collect();
        assert_eq!(
            args.iter()
                .filter(|arg| arg.starts_with("--settings="))
                .count(),
            1
        );
        assert!(args
            .windows(2)
            .any(|w| w == ["--allowedTools", "Read,Grep,Glob"]));
    }
}

#[test]
fn caller_settings_invalid_files_and_relay_hook_conflicts_fail_before_spawn() {
    let dir = tempfile::tempdir().unwrap();
    let record = dir.path().join("child-args");
    for (name, content, diagnostic) in [
        ("missing.json", None, "cannot read --settings"),
        ("unreadable-dir", None, "cannot read --settings"),
        ("invalid.json", Some("{"), "invalid --settings JSON"),
        ("scalar.json", Some("null"), "must contain a JSON object"),
        (
            "conflict.json",
            Some(r#"{"hooks":{"Stop":[]}}"#),
            "conflicts with a required relay hook",
        ),
    ] {
        let path = dir.path().join(name);
        if let Some(content) = content {
            std::fs::write(&path, content).unwrap();
        } else if name == "unreadable-dir" {
            std::fs::create_dir(&path).unwrap();
        }
        let out = run(
            claude_print()
                .env("HOME", dir.path())
                .env("XDG_CONFIG_HOME", dir.path())
                .env("MOCK_RECORD_ARGS", &record)
                .arg("--settings")
                .arg(&path)
                .arg("reply pong"),
            BUDGET,
        );
        assert_eq!(out.code, Some(2), "{name}: {out:?}");
        assert!(out.stderr.contains(diagnostic), "{name}: {out:?}");
        assert!(!record.exists(), "{name} spawned a child");
    }
}

/// Set up a temporary config directory for a test and return the temp dir.
/// The caller must keep the TempDir alive for the duration of the test.
fn setup_temp_config() -> TempDir {
    let temp_dir = tempfile::tempdir().expect("failed to create temp config dir");
    let config_dir = temp_dir.path().join("claude-print");
    std::fs::create_dir_all(&config_dir).expect("failed to create config dir");
    std::fs::write(config_dir.join("config.toml"), "").expect("failed to create config file");
    temp_dir
}

/// Set up a temporary config directory with a malformed config file.
/// Returns the temp dir; caller must keep it alive for the test duration.
fn setup_malformed_config(config_content: &str) -> TempDir {
    let temp_dir = tempfile::tempdir().expect("failed to create temp config dir");
    let config_dir = temp_dir.path().join("claude-print");
    std::fs::create_dir_all(&config_dir).expect("failed to create config dir");
    std::fs::write(config_dir.join("config.toml"), config_content)
        .expect("failed to create malformed config file");
    temp_dir
}

// ── AS-1: default text mode ─────────────────────────────────────────────────

/// `claude-print --claude-binary <mock> 'test prompt'` → exit 0, non-empty text
/// on stdout, and the output must not be valid JSON.
#[test]
fn as1_text_mode_exit0_nonempty_not_json() {
    let _temp_config = setup_temp_config();
    let out = run(claude_print().arg("test prompt"), BUDGET);

    assert_eq!(
        out.code,
        Some(0),
        "AS-1: expected exit 0, got {:?}\nstdout:\n{}\nstderr:\n{}",
        out.code,
        out.stdout,
        out.stderr
    );
    assert!(
        !out.stdout.trim().is_empty(),
        "AS-1: stdout must be non-empty\nstderr:\n{}",
        out.stderr
    );
    assert!(
        serde_json::from_str::<serde_json::Value>(out.stdout.trim()).is_err(),
        "AS-1: text-mode stdout must NOT be valid JSON, got:\n{}",
        out.stdout
    );
}

// ── Trust dialog: caret on the refusing entry (claudepr-fe3d3160) ───────────

/// Every driven mock-claude run renders the claude 2.1.263 trust dialog with the
/// REFUSING entry highlighted, and the mock confirms whatever is highlighted —
/// exiting 3 the instant a driver confirms "No, exit". A happy-path run
/// therefore proves the dismissal moved the caret onto "Yes, I trust this
/// folder" before pressing Enter: if this test fails with exit 3 (or with the
/// old `internal_error` / "exited before Stop hook" shape), the bare-CR
/// dismissal regression has returned.
#[test]
fn trust_dialog_caret_on_refuse_dismissed_via_trusting_entry() {
    let _temp_config = setup_temp_config();
    let out = run(claude_print().arg("test prompt"), BUDGET);

    assert_ne!(
        out.code,
        Some(3),
        "mock confirmed the highlighted 'No, exit' entry — a bare-CR dismissal sent the session \
         to its death (claudepr-fe3d3160)\nstderr:\n{}",
        out.stderr
    );
    assert_eq!(
        out.code,
        Some(0),
        "expected exit 0 through the caret-on-refuse trust dialog, got {:?}\nstdout:\n{}\nstderr:\n{}",
        out.code,
        out.stdout,
        out.stderr
    );
    assert!(
        !out.stderr.contains("No, exit"),
        "stderr must not carry the refusing-entry diagnostic:\n{}",
        out.stderr
    );
    assert!(
        !out.stdout.contains("internal_error"),
        "the trust-dialog failure used to surface as internal_error:\n{}",
        out.stdout
    );
}

/// claudepr-3032a5f7: a trust dialog whose trusting entry cannot be positively
/// identified must fail the run immediately and recognizably — exit 2, stderr
/// naming the trust dialog and the --pretrust-cwd escape hatch — never the
/// late "claude exited before Stop hook fired" internal_error that masked the
/// original defect. The mock renders entries that classify as neither
/// trusting nor refusing; a driver that guesses (bare CR) or wedges would
/// fail these assertions instead of silently succeeding.
#[test]
fn trust_dialog_unresolved_refusal_exits_2_naming_the_dialog() {
    let _temp_config = setup_temp_config();
    let out = run_with(
        claude_print().arg("test prompt"),
        BUDGET,
        Stdio::null(),
        Some(("MOCK_TRUST_WORDING", "unresolvable")),
    );

    assert_eq!(
        out.code,
        Some(2),
        "unresolved trust dialog must exit 2 (Setup), got {:?}\nstdout:\n{}\nstderr:\n{}",
        out.code,
        out.stdout,
        out.stderr
    );
    assert!(
        out.stderr.contains("trust dialog"),
        "stderr must name the trust dialog:\n{}",
        out.stderr
    );
    assert!(
        out.stderr.contains("--pretrust-cwd"),
        "the refusal must name the escape hatch:\n{}",
        out.stderr
    );
    assert!(
        !out.stderr.contains("claude exited before Stop hook fired"),
        "the trust-dialog refusal must not surface as the old Stop-hook error:\n{}",
        out.stderr
    );
}

// ── AS-2: --output-format json ──────────────────────────────────────────────

/// `claude-print --claude-binary <mock> --output-format json 'test prompt'` →
/// exit 0 and a single-line `result` object with every required field.
#[test]
fn as2_json_mode_exit0_valid_result_object() {
    let _temp_config = setup_temp_config();
    let out = run(
        claude_print()
            .arg("--output-format")
            .arg("json")
            .arg("test prompt"),
        BUDGET,
    );

    assert_eq!(
        out.code,
        Some(0),
        "AS-2: expected exit 0, got {:?}\nstdout:\n{}\nstderr:\n{}",
        out.code,
        out.stdout,
        out.stderr
    );

    // Single line (no embedded newlines in the payload).
    let trimmed = out.stdout.trim();
    assert!(
        !trimmed.contains('\n'),
        "AS-2: JSON result must be a single line, got:\n{}",
        out.stdout
    );

    let v: serde_json::Value = serde_json::from_str(trimmed).unwrap_or_else(|e| {
        panic!(
            "AS-2: stdout is not valid JSON: {e}\n  raw:\n{}",
            out.stdout
        )
    });

    assert_eq!(v["type"], "result", "AS-2: type must be 'result'");
    assert_eq!(v["subtype"], "success", "AS-2: subtype must be 'success'");
    assert_eq!(v["is_error"], false, "AS-2: is_error must be false");
    let result_text = v["result"]
        .as_str()
        .unwrap_or_else(|| panic!("AS-2: result must be a string, got: {:?}", v["result"]));
    assert!(!result_text.is_empty(), "AS-2: result must be non-empty");
    assert!(
        v.get("claude_version").and_then(|c| c.as_str()).is_some(),
        "AS-2: claude_version must be present and a string"
    );
    assert!(
        v.get("usage").map(|u| u.is_object()).unwrap_or(false),
        "AS-2: usage object must be present"
    );
}

// ── AS-5: missing claude binary ─────────────────────────────────────────────

/// `claude-print --claude-binary /nonexistent 'hello'` → exit 2 and a
/// human-readable stderr message that names the missing binary.
#[test]
fn as5_missing_binary_text_mode_exit2_stderr_message() {
    let mut cmd = Command::new(workspace_bin("claude-print"));
    cmd.arg("--claude-binary").arg("/nonexistent").arg("hello");

    let out = run(&mut cmd, BUDGET);

    assert_eq!(
        out.code,
        Some(2),
        "AS-5 (text): expected exit 2, got {:?}\nstdout:\n{}\nstderr:\n{}",
        out.code,
        out.stdout,
        out.stderr
    );
    assert!(
        out.stderr.contains("not found"),
        "AS-5 (text): stderr must say the binary was not found, got:\n{}",
        out.stderr
    );
    assert!(
        out.stderr.contains("/nonexistent"),
        "AS-5 (text): stderr must name the missing binary path, got:\n{}",
        out.stderr
    );
}

/// Same failure under `--output-format json` surfaces as a structured result
/// object on stdout with `is_error=true` (exit 2).
#[test]
fn as5_missing_binary_json_mode_is_error_true() {
    let mut cmd = Command::new(workspace_bin("claude-print"));
    cmd.arg("--claude-binary")
        .arg("/nonexistent")
        .arg("--output-format")
        .arg("json")
        .arg("hello");

    let out = run(&mut cmd, BUDGET);

    assert_eq!(
        out.code,
        Some(2),
        "AS-5 (json): expected exit 2, got {:?}\nstdout:\n{}\nstderr:\n{}",
        out.code,
        out.stdout,
        out.stderr
    );

    let trimmed = out.stdout.trim();
    let v: serde_json::Value = serde_json::from_str(trimmed).unwrap_or_else(|e| {
        panic!(
            "AS-5 (json): stdout must be valid JSON: {e}\n  raw:\n{}",
            out.stdout
        )
    });
    assert_eq!(v["is_error"], true, "AS-5 (json): is_error must be true");
    assert_eq!(v["type"], "result", "AS-5 (json): type must be 'result'");
    assert!(
        v.get("error_message")
            .and_then(|m| m.as_str())
            .map(|m| m.contains("/nonexistent"))
            .unwrap_or(false),
        "AS-5 (json): error_message must name the missing binary, got:\n{}",
        out.stdout
    );
}

// ── AS-6: --verbose timing traces (bf-1bg4) ─────────────────────────────────
//
// Implements AC1 of the parent bead end-to-end: `--verbose` must be externally
// observable. The built binary, run against mock-claude, must emit at least one
// `[claude-print <ms>ms]` timing trace to stderr; the *same* invocation WITHOUT
// `--verbose` must emit none (the tracer is a no-op on the hot path); and the
// two stderrs must differ. That last assertion is the regression guard — if a
// future change moves traces onto the un-flagged path, or drops them from the
// flagged one, this catches it.

/// True if `stderr` contains at least one `[claude-print <ms>ms] ...` timing
/// trace line — the exact shape `Tracer::trace` emits (src/verbose.rs). Hand
/// rolled rather than pulling in the `regex` dev-dependency: the pattern is a
/// fixed prefix `[claude-print ` + one-or-more ASCII digits + `ms]`.
fn has_claude_print_trace(stderr: &str) -> bool {
    stderr.lines().any(|line| {
        let Some(rest) = line.strip_prefix("[claude-print ") else {
            return false;
        };
        let n = rest.chars().take_while(|c| c.is_ascii_digit()).count();
        n > 0 && rest[n..].starts_with("ms]")
    })
}

/// `--verbose` surfaces `[claude-print <ms>ms]` traces; without it, none appear.
/// AC1 of parent bf-1bg4: the flag must be observable, and the two stderrs must
/// differ so a regression that silently shifts traces onto (or off of) the
/// flagged path is caught.
#[test]
fn as6_verbose_emits_trace_lines_and_nonverbose_emits_none() {
    let _temp_config = setup_temp_config();
    // Verbose run: --verbose must surface at least one timing trace on stderr.
    let verbose = run(claude_print().arg("--verbose").arg("test prompt"), BUDGET);
    assert_eq!(
        verbose.code,
        Some(0),
        "AS-6 (verbose): expected exit 0, got {:?}\nstdout:\n{}\nstderr:\n{}",
        verbose.code,
        verbose.stdout,
        verbose.stderr,
    );
    assert!(
        has_claude_print_trace(&verbose.stderr),
        "AS-6 (verbose): stderr must contain a `[claude-print <ms>ms]` trace \
         line, got:\n{}",
        verbose.stderr,
    );

    // Same invocation WITHOUT --verbose: no trace lines on stderr.
    let quiet = run(claude_print().arg("test prompt"), BUDGET);
    assert_eq!(
        quiet.code,
        Some(0),
        "AS-6 (quiet): expected exit 0, got {:?}\nstdout:\n{}\nstderr:\n{}",
        quiet.code,
        quiet.stdout,
        quiet.stderr,
    );
    assert!(
        !has_claude_print_trace(&quiet.stderr),
        "AS-6 (quiet): stderr must NOT contain any `[claude-print <ms>ms]` \
         trace line, got:\n{}",
        quiet.stderr,
    );

    // The two stderrs must differ — verbose adds traces the quiet run lacks.
    assert_ne!(
        verbose.stderr, quiet.stderr,
        "AS-6: verbose and non-verbose stderr must differ (verbose adds traces)"
    );
}

// ── EC-7: Stop fires before PROMPT_INJECTED (bf-3i07) ───────────────────────
//
// Implements the plan's "Mock PTY Integration Tests" row: with
// MOCK_STOP_BEFORE_INJECT=1 the mock-claude fixture fires the Stop hook
// immediately, with no trust-dialog output and no delay — before
// claude-print's startup scanner can reach PROMPT_INJECTED. This is the EC-7
// condition: a response to a prompt that was never sent (a session identity
// leak that EC-11 in pty.rs prevents in normal operation; the session.rs
// check is the defense-in-depth backstop). The session must NOT silently
// accept the response — it returns a Setup error (exit 2, is_error:true).

/// `MOCK_STOP_BEFORE_INJECT=1` in text mode → exit 2 and a stderr message that
/// names the EC-7 condition. Text-mode errors are stderr-only, so stdout is
/// empty (no response text leaks through for an unsent prompt).
#[test]
fn ec7_stop_before_inject_text_mode_exit2_stderr() {
    let _temp_config = setup_temp_config();
    let out = run_with(
        claude_print().arg("test prompt"),
        BUDGET,
        Stdio::null(),
        Some(("MOCK_STOP_BEFORE_INJECT", "1")),
    );

    assert_eq!(
        out.code,
        Some(2),
        "EC-7 (text): expected exit 2, got {:?}\nstdout:\n{}\nstderr:\n{}",
        out.code,
        out.stdout,
        out.stderr
    );
    assert!(
        out.stdout.is_empty(),
        "EC-7 (text): stdout must be empty (text errors are stderr-only), got:\n{}",
        out.stdout
    );
    assert!(
        out.stderr.contains("EC-7"),
        "EC-7 (text): stderr must name the EC-7 condition, got:\n{}",
        out.stderr
    );
}

/// `MOCK_STOP_BEFORE_INJECT=1` under `--output-format json` → exit 2 and a
/// `result` object on stdout with `is_error: true` — the plan's exact EC-7
/// contract ("exit 2, is_error: true in output").
#[test]
fn ec7_stop_before_inject_json_mode_is_error_true() {
    let _temp_config = setup_temp_config();
    let out = run_with(
        claude_print()
            .arg("--output-format")
            .arg("json")
            .arg("test prompt"),
        BUDGET,
        Stdio::null(),
        Some(("MOCK_STOP_BEFORE_INJECT", "1")),
    );

    assert_eq!(
        out.code,
        Some(2),
        "EC-7 (json): expected exit 2, got {:?}\nstdout:\n{}\nstderr:\n{}",
        out.code,
        out.stdout,
        out.stderr
    );

    let trimmed = out.stdout.trim();
    let v: serde_json::Value = serde_json::from_str(trimmed).unwrap_or_else(|e| {
        panic!(
            "EC-7 (json): stdout must be valid JSON: {e}\n  raw:\n{}",
            out.stdout
        )
    });
    assert_eq!(v["type"], "result", "EC-7 (json): type must be 'result'");
    assert_eq!(v["is_error"], true, "EC-7 (json): is_error must be true");
    assert_eq!(
        v["subtype"], "internal_error",
        "EC-7 (json): subtype must be the Setup 'internal_error'"
    );
    assert!(
        v.get("error_message")
            .and_then(|m| m.as_str())
            .map(|m| m.contains("EC-7"))
            .unwrap_or(false),
        "EC-7 (json): error_message must name the EC-7 condition, got:\n{}",
        out.stdout
    );
}

// ── stream-json ─────────────────────────────────────────────────────────────

/// `claude-print --claude-binary <mock> --output-format stream-json 'test prompt'`
/// → exit 0, and every stdout line (if any) is valid JSON.
///
/// mock-claude does not write the transcript JSONL file yet (that is the
/// bf-3isy follow-up), so the live reader currently forwards nothing — hence
/// the per-line check is the contract here: whatever stream-json emits must be
/// JSON, never free text.
#[test]
fn stream_json_mode_exit0_each_line_valid_json() {
    let out = run(
        claude_print()
            .arg("--output-format")
            .arg("stream-json")
            .arg("test prompt"),
        BUDGET,
    );

    assert_eq!(
        out.code,
        Some(0),
        "stream-json: expected exit 0, got {:?}\nstdout:\n{}\nstderr:\n{}",
        out.code,
        out.stdout,
        out.stderr
    );

    for (i, line) in out.stdout.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let _: serde_json::Value = serde_json::from_str(line).unwrap_or_else(|e| {
            panic!(
                "stream-json: line {} is not valid JSON: {e}\n  line: {line}",
                i + 1
            )
        });
    }
}

// ── No prompt ───────────────────────────────────────────────────────────────

/// No positional prompt and stdin wired to /dev/null → exit 4.
#[test]
fn no_prompt_exit4() {
    let out = run(claude_print().stdin(Stdio::null()), BUDGET);

    assert_eq!(
        out.code,
        Some(4),
        "no-prompt: expected exit 4, got {:?}\nstdout:\n{}\nstderr:\n{}",
        out.code,
        out.stdout,
        out.stderr
    );
    assert!(
        out.stderr.contains("no prompt"),
        "no-prompt: stderr should explain the missing prompt, got:\n{}",
        out.stderr
    );
}

// ── --version ───────────────────────────────────────────────────────────────

/// `claude-print --claude-binary <mock> --version` → exit 0, stdout contains
/// both `claude-print` and `wrapping`.
#[test]
fn version_flag_exit0_names_claude_print_and_wrapping() {
    let out = run(claude_print().arg("--version"), BUDGET);

    assert_eq!(
        out.code,
        Some(0),
        "--version: expected exit 0, got {:?}\nstdout:\n{}\nstderr:\n{}",
        out.code,
        out.stdout,
        out.stderr
    );
    assert!(
        out.stdout.contains("claude-print"),
        "--version: stdout must contain 'claude-print', got:\n{}",
        out.stdout
    );
    assert!(
        out.stdout.contains("wrapping"),
        "--version: stdout must contain 'wrapping', got:\n{}",
        out.stdout
    );
}

// ── Hook inheritance: --setting-sources= forwarding (bf-390l, HR-5) ──────────
//
// Implements the plan's "Hook Inheritance Tests > --no-inherit-hooks flag"
// spec: `--setting-sources=` must be ABSENT from the child argv in default
// mode (so the user's ~/.claude/settings.json hooks fire alongside the relay
// hook — Hard Requirement 5) and PRESENT when `--no-inherit-hooks` is passed
// (isolation mode). The child argv is captured via mock-claude's
// MOCK_RECORD_ARGS seam, which dumps argv NUL-separated (mirroring
// /proc/<pid>/cmdline) on the session child only — the `--version` probe
// claude-print runs before spawn is skipped by mock-claude so it can't
// overwrite the recording.

/// Read mock-claude's MOCK_RECORD_ARGS dump (NUL-separated argv) into a
/// `Vec<String>`, panicking if the file was never written.
fn read_recorded_argv(path: &std::path::Path) -> Vec<String> {
    let bytes = std::fs::read(path).unwrap_or_else(|e| {
        panic!(
            "MOCK_RECORD_ARGS file was not written at {}: {e}",
            path.display()
        )
    });
    bytes
        .split(|b| *b == 0)
        .filter(|s| !s.is_empty())
        .map(|s| String::from_utf8_lossy(s).into_owned())
        .collect()
}

/// Default mode (no `--no-inherit-hooks`) MUST NOT forward `--setting-sources=`,
/// so user hooks fire alongside the relay hook (HR-5). The relay `--settings=`
/// is always present, proving the recording captured the real session child's
/// argv rather than a `--version` probe.
#[test]
fn default_mode_omits_setting_sources_in_child_argv() {
    let dir = TempDir::new().unwrap();
    let record = dir.path().join("child_argv");
    let record_str = record.to_string_lossy().into_owned();

    let out = run_with(
        claude_print().arg("test prompt"),
        BUDGET,
        Stdio::null(),
        Some(("MOCK_RECORD_ARGS", record_str.as_str())),
    );

    assert_eq!(
        out.code,
        Some(0),
        "default mode: expected exit 0\nstdout:\n{}\nstderr:\n{}",
        out.stdout,
        out.stderr
    );

    let args = read_recorded_argv(&record);

    // Sanity: the relay --settings=<temp>/settings.json is ALWAYS forwarded.
    assert!(
        args.iter().any(|a| a.starts_with("--settings=")),
        "default mode: relay --settings= must be in child argv, got: {:?}",
        args
    );
    // HR-5: --setting-sources= must be ABSENT in default mode.
    assert!(
        !args.iter().any(|a| a.starts_with("--setting-sources=")),
        "default mode (HR-5): --setting-sources= must NOT be forwarded to the \
         child, got: {:?}",
        args
    );
}

/// `--no-inherit-hooks` (isolation mode) MUST forward `--setting-sources=` so
/// the child loads no standard settings sources — only the relay hook fires.
/// The plan accepts either the empty form (`--setting-sources=`, OQ-2 primary)
/// or `--setting-sources=none` (PO-2 fallback); the current implementation uses
/// the empty form.
#[test]
fn no_inherit_hooks_forwards_setting_sources_in_child_argv() {
    let dir = TempDir::new().unwrap();
    let record = dir.path().join("child_argv");
    let record_str = record.to_string_lossy().into_owned();

    let out = run_with(
        claude_print().arg("--no-inherit-hooks").arg("test prompt"),
        BUDGET,
        Stdio::null(),
        Some(("MOCK_RECORD_ARGS", record_str.as_str())),
    );

    assert_eq!(
        out.code,
        Some(0),
        "isolation mode: expected exit 0\nstdout:\n{}\nstderr:\n{}",
        out.stdout,
        out.stderr
    );

    let args = read_recorded_argv(&record);

    let has_sources = args
        .iter()
        .any(|a| a == "--setting-sources=" || a == "--setting-sources=none");
    assert!(
        has_sources,
        "isolation mode: --setting-sources= must be forwarded to the child, \
         got: {:?}",
        args
    );
}

// ── inherit_hooks config key (claudepr-41ba7be2) ─────────────────────────────
//
// The `[defaults]` table's `inherit_hooks` key is the config-file route to the
// same decision the `--no-inherit-hooks` flag makes. These tests prove the
// precedence chain end-to-end through the compiled binary:
//
//   CLI --no-inherit-hooks  >  [defaults] inherit_hooks  >  built-in true
//
// and that in EVERY mode the relay `--settings=` file stays forwarded —
// isolation suppresses the standard settings sources (user/project/local, so
// the user's hooks never fire) but never the relay hook claude-print's own
// Stop detection depends on. The mock simulates a user-settings hook with a
// filesystem side effect via MOCK_USER_HOOK_MARKER: the marker exists iff the
// child could load standard sources (no `--setting-sources` spelling in argv).

/// Set up a temporary config directory whose config.toml holds `content`.
/// Identical to [`setup_malformed_config`] but named for valid content; the
/// caller must keep the TempDir alive for the test duration.
fn setup_config_content(content: &str) -> TempDir {
    setup_malformed_config(content)
}

/// `inherit_hooks = false` in the config file, no CLI flag → isolated run:
/// `--setting-sources=` IS forwarded (so the simulated user-settings hook must
/// NOT fire), while the relay `--settings=` is STILL forwarded — isolation
/// never suppresses the relay hook, or Stop would never arrive.
#[test]
fn inherit_hooks_config_false_isolates_hooks() {
    let _config = setup_config_content("[defaults]\ninherit_hooks = false\n");
    let dir = TempDir::new().unwrap();
    let record = dir.path().join("child_argv");
    let marker = dir.path().join("user_hook_fired");

    let mut cmd = claude_print();
    cmd.arg("test prompt");
    cmd.env("XDG_CONFIG_HOME", _config.path());
    cmd.env("MOCK_RECORD_ARGS", &record);
    cmd.env("MOCK_USER_HOOK_MARKER", &marker);

    let out = run(&mut cmd, BUDGET);
    assert_eq!(
        out.code,
        Some(0),
        "config inherit_hooks=false: expected exit 0\nstdout:\n{}\nstderr:\n{}",
        out.stdout,
        out.stderr
    );

    let args = read_recorded_argv(&record);
    assert!(
        args.iter().any(|a| a == "--setting-sources="),
        "config inherit_hooks=false: --setting-sources= must be forwarded, got: {:?}",
        args
    );
    assert!(
        args.iter().any(|a| a.starts_with("--settings=")),
        "config inherit_hooks=false: relay --settings= must STILL be forwarded \
         (isolation never suppresses the relay hook), got: {:?}",
        args
    );
    assert!(
        !marker.exists(),
        "config inherit_hooks=false: the simulated user-settings hook must NOT \
         fire (standard sources are suppressed), but the marker was written to {}",
        marker.display()
    );
}

/// `inherit_hooks = true` in the config file, no CLI flag → inherited run:
/// no `--setting-sources` in the child argv (the flag is OMITTED, matching
/// `claude -p`), so the simulated user-settings hook DOES fire alongside the
/// relay hook.
#[test]
fn inherit_hooks_config_true_inherits_hooks() {
    let _config = setup_config_content("[defaults]\ninherit_hooks = true\n");
    let dir = TempDir::new().unwrap();
    let record = dir.path().join("child_argv");
    let marker = dir.path().join("user_hook_fired");

    let mut cmd = claude_print();
    cmd.arg("test prompt");
    cmd.env("XDG_CONFIG_HOME", _config.path());
    cmd.env("MOCK_RECORD_ARGS", &record);
    cmd.env("MOCK_USER_HOOK_MARKER", &marker);

    let out = run(&mut cmd, BUDGET);
    assert_eq!(
        out.code,
        Some(0),
        "config inherit_hooks=true: expected exit 0\nstdout:\n{}\nstderr:\n{}",
        out.stdout,
        out.stderr
    );

    let args = read_recorded_argv(&record);
    assert!(
        !args.iter().any(|a| a.starts_with("--setting-sources")),
        "config inherit_hooks=true: --setting-sources must be OMITTED from the \
         child argv, got: {:?}",
        args
    );
    assert!(
        args.iter().any(|a| a.starts_with("--settings=")),
        "config inherit_hooks=true: relay --settings= must still be forwarded, \
         got: {:?}",
        args
    );
    assert!(
        marker.exists(),
        "config inherit_hooks=true: the simulated user-settings hook must fire \
         (standard sources load alongside the relay hook)"
    );
}

/// Config says `inherit_hooks = true`, CLI passes `--no-inherit-hooks` → the
/// CLI wins: `--setting-sources=` IS forwarded and the simulated user hook
/// does NOT fire. Pins the first tier of the precedence chain (the two tests
/// above pin the config tier and the built-in default is covered by the
/// plain-default-mode argv test).
#[test]
fn no_inherit_hooks_flag_overrides_config_inherit_hooks_true() {
    let _config = setup_config_content("[defaults]\ninherit_hooks = true\n");
    let dir = TempDir::new().unwrap();
    let record = dir.path().join("child_argv");
    let marker = dir.path().join("user_hook_fired");

    let mut cmd = claude_print();
    cmd.arg("--no-inherit-hooks").arg("test prompt");
    cmd.env("XDG_CONFIG_HOME", _config.path());
    cmd.env("MOCK_RECORD_ARGS", &record);
    cmd.env("MOCK_USER_HOOK_MARKER", &marker);

    let out = run(&mut cmd, BUDGET);
    assert_eq!(
        out.code,
        Some(0),
        "CLI flag over config inherit_hooks=true: expected exit 0\nstdout:\n{}\nstderr:\n{}",
        out.stdout,
        out.stderr
    );

    let args = read_recorded_argv(&record);
    assert!(
        args.iter().any(|a| a == "--setting-sources="),
        "CLI --no-inherit-hooks must override config inherit_hooks=true: \
         --setting-sources= must be forwarded, got: {:?}",
        args
    );
    assert!(
        !marker.exists(),
        "CLI --no-inherit-hooks must override config inherit_hooks=true: the \
         simulated user-settings hook must NOT fire"
    );
}

// ── --dangerously-skip-permissions flag (bf-2v7m) ─────────────────────────────────
//
// Implements the acceptance criteria for bead bf-2v7m: when the flag is NOT
// passed, '--dangerously-skip-permissions' must NOT appear in the child argv;
// when the flag IS passed, it must appear EXACTLY ONCE. This guards against the
// regression where session.rs unconditionally pushed the flag (making the CLI
// flag inert) and main.rs duplicated it when passed.

/// WITHOUT `--dangerously-skip-permissions`: the flag must NOT appear in the
/// child argv at all (permissions are NOT skipped by default).
#[test]
fn dangerously_skip_permissions_flag_absent_when_not_passed() {
    let dir = TempDir::new().unwrap();
    let record = dir.path().join("child_argv");
    let record_str = record.to_string_lossy().into_owned();

    let out = run_with(
        claude_print().arg("test prompt"),
        BUDGET,
        Stdio::null(),
        Some(("MOCK_RECORD_ARGS", record_str.as_str())),
    );

    assert_eq!(
        out.code,
        Some(0),
        "without flag: expected exit 0\nstdout:\n{}\nstderr:\n{}",
        out.stdout,
        out.stderr
    );

    let args = read_recorded_argv(&record);

    // Sanity: the relay --settings=<temp>/settings.json is ALWAYS forwarded.
    assert!(
        args.iter().any(|a| a.starts_with("--settings=")),
        "without flag: relay --settings= must be in child argv, got: {:?}",
        args
    );
    // bf-2v7m: --dangerously-skip-permissions must be ABSENT when not passed.
    assert!(
        !args
            .iter()
            .any(|a| a.contains("dangerously-skip-permissions")),
        "without flag: --dangerously-skip-permissions must NOT be in child argv, \
         got: {:?}",
        args
    );
}

/// WITH `--dangerously-skip-permissions`: the flag MUST appear EXACTLY ONCE in
/// the child argv (not duplicated, not missing).
#[test]
fn dangerously_skip_permissions_flag_appears_exactly_once_when_passed() {
    let dir = TempDir::new().unwrap();
    let record = dir.path().join("child_argv");
    let record_str = record.to_string_lossy().into_owned();

    let out = run_with(
        claude_print()
            .arg("--dangerously-skip-permissions")
            .arg("test prompt"),
        BUDGET,
        Stdio::null(),
        Some(("MOCK_RECORD_ARGS", record_str.as_str())),
    );

    assert_eq!(
        out.code,
        Some(0),
        "with flag: expected exit 0\nstdout:\n{}\nstderr:\n{}",
        out.stdout,
        out.stderr
    );

    let args = read_recorded_argv(&record);

    // Count occurrences of --dangerously-skip-permissions.
    let count = args
        .iter()
        .filter(|a| a.contains("dangerously-skip-permissions"))
        .count();

    assert_eq!(
        count, 1,
        "with flag: --dangerously-skip-permissions must appear EXACTLY ONCE in \
         child argv, got {} occurrences in {:?}",
        count, args
    );
}

// ── --no-inherit-hooks + --dangerously-skip-permissions (claudepr-2a2c50c2) ────
//
// Isolation mode forwards `--setting-sources=`, so the child loads none of the
// user's settings — including the `skipDangerousModePermissionPrompt`
// acknowledgement that keeps `--dangerously-skip-permissions` from rendering
// its bypass-warning dialog. Real claude 2.1.346 renders that dialog LATE
// (measured well past the startup sequencer's 400 ms idle fallback), with
// "No, exit" highlighted by default, and whichever Enter arrives next — the
// idle fallback's bare CR, or the injected prompt's trailing CR once the
// sequencer has left its dialog-blind phases — confirms the refusal and the
// child exits before the turn. claude-print then failed with exit 2 / "claude
// exited before Stop hook fired", which is what killed 21 of 22 NEEDLE
// claude-print attempts between 2026-11-30 and 2026-12-12. The fix: isolation
// mode carries the ONE acknowledgement in the relay settings (verified live:
// `--settings` values load even under an empty `--setting-sources=`, so the
// dialog never renders). mock-claude's `MOCK_BYPASS_DIALOG` knob models that
// measured contract, including the late render (MOCK_BYPASS_DIALOG_DELAY_MS,
// default 600 ms — deliberately past the idle fallback), so these tests fail
// against the pre-fix driver.

/// Shared plumbing for the bypass-dialog regression runs: hermetic HOME (the
/// mock's trust read and every transcript land there), a separate workdir, the
/// knobs above, and `--pretrust-cwd` so the trusted-session welcome burst is
/// what renders when the bypass dialog is suppressed (the idle fallback needs
/// ≥200 bytes — a totally silent trusted session would ride the 45 s hard
/// timeout instead).
struct BypassWorld {
    home: TempDir,
    workdir: TempDir,
    recorded_settings: std::path::PathBuf,
}

impl BypassWorld {
    fn new() -> Self {
        let home = TempDir::new().unwrap();
        let workdir = TempDir::new().unwrap();
        let recorded_settings = home.path().join("recorded-relay-settings.json");
        Self {
            home,
            workdir,
            recorded_settings,
        }
    }

    /// claude-print command wired for the regression shape: the mock backend,
    /// the hermetic HOME, trust read from that HOME's `.claude.json`, the
    /// bypass-dialog knob with the late render, settings capture, running in
    /// the workdir with `--pretrust-cwd`.
    fn cmd(&self) -> Command {
        let mut cmd = claude_print();
        cmd.current_dir(self.workdir.path())
            .env("HOME", self.home.path())
            .env("XDG_CONFIG_HOME", self.home.path())
            .env("MOCK_TRUST_FROM_CLAUDE_JSON", "1")
            .env("MOCK_BYPASS_DIALOG", "1")
            .env("MOCK_BYPASS_DIALOG_DELAY_MS", "600")
            .env("MOCK_RECORD_SETTINGS", &self.recorded_settings)
            .arg("--pretrust-cwd");
        cmd
    }

    fn recorded_relay_settings(&self) -> serde_json::Value {
        serde_json::from_slice(&std::fs::read(&self.recorded_settings).unwrap_or_else(|e| {
            panic!(
                "read recorded relay settings {}: {e}",
                self.recorded_settings.display()
            )
        }))
        .expect("recorded relay settings must be valid JSON")
    }
}

/// THE regression: both flags together must complete the turn. Before the fix
/// the relay settings carried no acknowledgement, the mock rendered the bypass
/// dialog 600 ms in, and the driver's bare-CR idle fallback confirmed the
/// highlighted "No, exit" — child exit 3, claude-print exit 2.
#[test]
fn no_inherit_hooks_with_dangerously_skip_permissions_completes_the_turn() {
    let world = BypassWorld::new();

    let out = run(
        world.cmd().args([
            "--dangerously-skip-permissions",
            "--no-inherit-hooks",
            "--output-format",
            "json",
            "test prompt",
        ]),
        BUDGET,
    );

    assert_eq!(
        out.code,
        Some(0),
        "both flags together must complete the turn\nstdout:\n{}\nstderr:\n{}",
        out.stdout,
        out.stderr
    );
    assert!(
        out.stdout.contains("Hello from mock_claude"),
        "the turn must have produced the mock's answer\nstdout:\n{}",
        out.stdout
    );
    // The dialogue never rendered: no bypass-dialog refusal on stderr.
    assert!(
        !out.stderr.contains("No, exit"),
        "the bypass dialog must never render under isolation mode:\n{}",
        out.stderr
    );
    // The suppression came from the relay settings carrying the acknowledgement.
    let relay = world.recorded_relay_settings();
    assert_eq!(
        relay["skipDangerousModePermissionPrompt"],
        serde_json::json!(true),
        "isolation mode must carry skipDangerousModePermissionPrompt in the \
         relay settings, got: {relay}"
    );
}

/// Isolation mode must inject ONLY the acknowledgement — the rest of the
/// caller's settings still merge, and the relay hooks stay intact.
#[test]
fn isolation_mode_relay_settings_preserve_caller_settings_and_relay_hooks() {
    let world = BypassWorld::new();
    let caller = world.home.path().join("caller.json");
    std::fs::write(
        &caller,
        r#"{"model":"sonnet","permissions":{"allow":["Read(./safe/**)"]}}"#,
    )
    .unwrap();

    let out = run(
        world
            .cmd()
            .arg("--no-inherit-hooks")
            .arg("--settings")
            .arg(&caller)
            .args(["--output-format", "json", "test prompt"]),
        BUDGET,
    );

    assert_eq!(
        out.code,
        Some(0),
        "isolation run with caller settings must succeed\nstdout:\n{}\nstderr:\n{}",
        out.stdout,
        out.stderr
    );
    let relay = world.recorded_relay_settings();
    assert_eq!(
        relay["skipDangerousModePermissionPrompt"],
        serde_json::json!(true),
        "isolation mode must add the acknowledgement, got: {relay}"
    );
    assert_eq!(
        relay["model"], "sonnet",
        "caller settings must survive the injection, got: {relay}"
    );
    assert_eq!(
        relay["permissions"]["allow"][0], "Read(./safe/**)",
        "caller permission rules must survive, got: {relay}"
    );
    for event in ["Stop", "UserPromptSubmit"] {
        assert_eq!(
            relay["hooks"][event][0]["hooks"][0]["type"], "command",
            "relay hook {event} must stay in the merged settings, got: {relay}"
        );
    }
}

/// Default (hook-inheriting) mode must NOT inject the acknowledgement: the
/// user's own settings sources load and carry it (Hard Requirement 5 — the
/// relay file stays the caller's settings plus claude-print's hooks).
#[test]
fn default_mode_does_not_inject_skip_dangerous_key() {
    let world = BypassWorld::new();

    // MOCK_BYPASS_DIALOG is set, but without `--setting-sources` the mock
    // models the user-settings acknowledgement as loaded — no dialog either
    // way; this test pins the relay FILE CONTENT, not the dialog.
    let out = run(
        world.cmd().args([
            "--dangerously-skip-permissions",
            "--output-format",
            "json",
            "test prompt",
        ]),
        BUDGET,
    );

    assert_eq!(
        out.code,
        Some(0),
        "dsp without isolation must succeed\nstdout:\n{}\nstderr:\n{}",
        out.stdout,
        out.stderr
    );
    let relay = world.recorded_relay_settings();
    assert!(
        relay.get("skipDangerousModePermissionPrompt").is_none(),
        "default mode must not inject the acknowledgement into the relay \
         settings, got: {relay}"
    );
}

/// An explicit caller value wins: isolation mode must not clobber a caller's
/// own `skipDangerousModePermissionPrompt` (either boolean — the caller owns
/// the consequence).
#[test]
fn explicit_caller_skip_dangerous_value_is_preserved_in_isolation_mode() {
    let world = BypassWorld::new();
    let caller = world.home.path().join("caller-false.json");
    std::fs::write(&caller, r#"{"skipDangerousModePermissionPrompt":false}"#).unwrap();

    // Knob off: this test pins the merged content only — with the knob on, a
    // preserved `false` renders the dialog by design (the caller asked for it).
    let out = run(
        claude_print()
            .current_dir(world.workdir.path())
            .env("HOME", world.home.path())
            .env("XDG_CONFIG_HOME", world.home.path())
            .env("MOCK_RECORD_SETTINGS", &world.recorded_settings)
            .arg("--pretrust-cwd")
            .arg("--no-inherit-hooks")
            .arg("--settings")
            .arg(&caller)
            .args(["--output-format", "json", "test prompt"]),
        BUDGET,
    );

    assert_eq!(
        out.code,
        Some(0),
        "the isolation run with an explicit caller value must succeed\n\
         stdout:\n{}\nstderr:\n{}",
        out.stdout,
        out.stderr
    );
    let relay = world.recorded_relay_settings();
    assert_eq!(
        relay["skipDangerousModePermissionPrompt"],
        serde_json::json!(false),
        "an explicit caller value must be preserved verbatim, got: {relay}"
    );
}

// ── Config parse error handling ────────────────────────────────────────────────

/// Malformed config file with unclosed bracket → exit 2, structured JSON error.
///
/// AC1-AC5 of bead claudepr-ea80e6b2:
/// 1. Creates malformed config file (unclosed bracket, invalid TOML)
/// 2. Runs claude-print with --output-format json
/// 3. Captures exit code (must be 2, not 0)
/// 4. Verifies stderr contains structured error JSON with required fields
/// 5. Verifies NO silent fallback occurs (exit code is 2, not 0)
#[test]
fn config_parse_error_unclosed_bracket_exit2_structured_json() {
    // Create a malformed config file with an unclosed bracket
    let malformed_config = r#"[defaults
model = "claude-opus-4-8""#;
    let temp_dir = setup_malformed_config(malformed_config);

    let mut cmd = Command::new(workspace_bin("claude-print"));
    cmd.arg("--claude-binary")
        .arg(workspace_bin("mock-claude"))
        .arg("--output-format")
        .arg("json")
        .arg("test prompt");
    // Set XDG_CONFIG_HOME to point to the temp config directory
    cmd.env("XDG_CONFIG_HOME", temp_dir.path());

    let out = run(&mut cmd, BUDGET);

    // AC3: Exit code must be 2 (Setup error), not 0 (silent fallback)
    assert_eq!(
        out.code,
        Some(2),
        "config parse error: expected exit 2, got {:?}\n\
         stdout:\n{}\nstderr:\n{}",
        out.code,
        out.stdout,
        out.stderr
    );

    // AC4: Verify stderr contains structured error JSON and stdout stays empty.
    assert!(
        out.stdout.is_empty(),
        "config parse error: stdout must be empty, got:\n{}",
        out.stdout
    );
    let trimmed = out.stderr.trim();
    let v: serde_json::Value = serde_json::from_str(trimmed).unwrap_or_else(|e| {
        panic!(
            "config parse error: stderr must be valid JSON, got parse error: {e}\n  \
             raw stderr:\n{}",
            out.stderr
        )
    });

    // AC4a: Must contain "type":"result"
    assert_eq!(
        v["type"], "result",
        "config parse error: JSON type must be 'result', got: {:?}\nstderr:\n{}",
        v["type"], out.stderr
    );

    // AC4b: Must contain "is_error":true
    assert_eq!(
        v["is_error"], true,
        "config parse error: is_error must be true, got: {:?}\nstderr:\n{}",
        v["is_error"], out.stderr
    );

    // AC4c: Must contain "subtype":"internal_error" (Setup errors map to internal_error)
    assert_eq!(
        v["subtype"], "internal_error",
        "config parse error: subtype must be 'internal_error', got: {:?}\nstderr:\n{}",
        v["subtype"], out.stderr
    );

    // AC4d: Must contain "error_message" with "invalid config" or similar
    assert!(
        v.get("error_message")
            .and_then(|m| m.as_str())
            .map(|m| m.contains("invalid config") || m.contains("config"))
            .unwrap_or(false),
        "config parse error: error_message must mention 'config', got: {:?}\nstderr:\n{}",
        v.get("error_message"),
        out.stderr
    );

    // AC4e: Must contain claude_version field
    assert!(
        v.get("claude_version").and_then(|v| v.as_str()).is_some(),
        "config parse error: must include claude_version field, got: {:?}\nstderr:\n{}",
        v.get("claude_version"),
        out.stderr
    );
}

/// Malformed config with invalid TOML syntax (duplicate keys) → exit 2, structured error.
#[test]
fn config_parse_error_duplicate_keys_exit2_structured_json() {
    let malformed_config = r#"[defaults]
model = "claude-opus-4-8"
model = "claude-haiku-4-5""#;
    let temp_dir = setup_malformed_config(malformed_config);

    let mut cmd = Command::new(workspace_bin("claude-print"));
    cmd.arg("--claude-binary")
        .arg(workspace_bin("mock-claude"))
        .arg("--output-format")
        .arg("json")
        .arg("test prompt");
    cmd.env("XDG_CONFIG_HOME", temp_dir.path());

    let out = run(&mut cmd, BUDGET);

    assert_eq!(
        out.code,
        Some(2),
        "duplicate keys config error: expected exit 2, got {:?}\nstdout:\n{}\nstderr:\n{}",
        out.code,
        out.stdout,
        out.stderr
    );

    assert!(out.stdout.is_empty(), "config error stdout must be empty");
    let trimmed = out.stderr.trim();
    let v: serde_json::Value = serde_json::from_str(trimmed).unwrap_or_else(|e| {
        panic!(
            "duplicate keys error: stderr must be valid JSON: {e}\n  raw:\n{}",
            out.stderr
        )
    });

    assert_eq!(v["type"], "result");
    assert_eq!(v["is_error"], true);
    assert_eq!(v["subtype"], "internal_error");
}

/// Config validation error (model name doesn't start with "claude-") → exit 2.
#[test]
fn config_validation_error_invalid_model_name_exit2_structured_json() {
    let invalid_config = r#"[defaults]
model = "gpt-4""#;
    let temp_dir = setup_malformed_config(invalid_config);

    let mut cmd = Command::new(workspace_bin("claude-print"));
    cmd.arg("--claude-binary")
        .arg(workspace_bin("mock-claude"))
        .arg("--output-format")
        .arg("json")
        .arg("test prompt");
    cmd.env("XDG_CONFIG_HOME", temp_dir.path());

    let out = run(&mut cmd, BUDGET);

    assert_eq!(
        out.code,
        Some(2),
        "model validation error: expected exit 2, got {:?}\nstdout:\n{}\nstderr:\n{}",
        out.code,
        out.stdout,
        out.stderr
    );

    assert!(out.stdout.is_empty(), "config error stdout must be empty");
    let trimmed = out.stderr.trim();
    let v: serde_json::Value = serde_json::from_str(trimmed).unwrap_or_else(|e| {
        panic!(
            "model validation error: stderr must be valid JSON: {e}\n  raw:\n{}",
            out.stderr
        )
    });

    assert_eq!(v["type"], "result");
    assert_eq!(v["is_error"], true);
    assert_eq!(v["subtype"], "internal_error");

    // Error message should mention model validation problem
    assert!(
        v.get("error_message")
            .and_then(|m| m.as_str())
            .map(|m| m.contains("model"))
            .unwrap_or(false),
        "model validation error: error_message must mention 'model', got: {:?}",
        v.get("error_message")
    );
}

/// Config validation error (max_turns out of range) → exit 2.
#[test]
fn config_validation_error_max_turns_out_of_range_exit2_structured_json() {
    let invalid_config = r#"[defaults]
max_turns = 0"#;
    let temp_dir = setup_malformed_config(invalid_config);

    let mut cmd = Command::new(workspace_bin("claude-print"));
    cmd.arg("--claude-binary")
        .arg(workspace_bin("mock-claude"))
        .arg("--output-format")
        .arg("json")
        .arg("test prompt");
    cmd.env("XDG_CONFIG_HOME", temp_dir.path());

    let out = run(&mut cmd, BUDGET);

    assert_eq!(
        out.code,
        Some(2),
        "max_turns validation error: expected exit 2, got {:?}\nstdout:\n{}\nstderr:\n{}",
        out.code,
        out.stdout,
        out.stderr
    );

    assert!(out.stdout.is_empty(), "config error stdout must be empty");
    let trimmed = out.stderr.trim();
    let v: serde_json::Value = serde_json::from_str(trimmed).unwrap_or_else(|e| {
        panic!(
            "max_turns validation error: stderr must be valid JSON: {e}\n  raw:\n{}",
            out.stderr
        )
    });

    assert_eq!(v["type"], "result");
    assert_eq!(v["is_error"], true);
    assert_eq!(v["subtype"], "internal_error");

    // Error message should mention max_turns validation problem
    assert!(
        v.get("error_message")
            .and_then(|m| m.as_str())
            .map(|m| m.contains("max_turns"))
            .unwrap_or(false),
        "max_turns validation error: error_message must mention 'max_turns', got: {:?}",
        v.get("error_message")
    );
}

// ── --mcp-config forwarding semantics (claudepr-af36fc41) ─────────────────────
//
// The config-file contract (docs/notes/config-file-contract.md §"--mcp-config:
// a config-shaped flag with no config tier") pins the boundary this section
// proves behaviorally through the mock child's MOCK_RECORD_ARGS argv dump:
//
//   * non-empty list → `--strict-mcp-config` exactly once, then one
//     `--mcp-config <entry>` pair per entry in entry order, after the relay
//     `--settings=` and before the forwarded `--model`/`--max-turns`;
//   * empty list (flag absent) → neither flag in the child argv;
//   * repeated, comma-delimited, and `=`-joined spellings are equivalent;
//   * no interaction with `Config::load_or_default` in either direction —
//     a config file that loads leaves the segment byte-identical, and a
//     config file that fails still exits 2 with the flag present, including
//     the closed-world rejection of an `mcp_config` `[defaults]` key;
//   * a missing value is a clap usage error answered before the config step.
//
// The pooled leg (the flag is inert on an already-launched worker) lives in
// `tests/pool_socket_e2e.rs` — pooled invocations do not build child argv at
// all. The argv shapes are additionally unit-tested at the source in
// `src/session.rs` (`build_child_argv_*`).

/// The `--mcp-config` forwarding segment of a recorded child argv: the index
/// of the (unique) `--strict-mcp-config` flag and the entry values that
/// follow it as `--mcp-config <value>` pairs. Panics when the strict flag is
/// absent — the flag-absent shape is asserted by its own test below, so a
/// missing flag here is a recording or forwarding defect worth failing on.
fn mcp_forwarding_segment(args: &[String]) -> (usize, Vec<String>) {
    let strict = args
        .iter()
        .position(|a| a == "--strict-mcp-config")
        .unwrap_or_else(|| panic!("--strict-mcp-config missing from child argv: {args:?}"));
    let occurrences = args
        .iter()
        .filter(|a| a.as_str() == "--strict-mcp-config")
        .count();
    assert_eq!(
        occurrences, 1,
        "--strict-mcp-config must appear EXACTLY ONCE, got {occurrences} in {args:?}"
    );
    let mut values = Vec::new();
    let mut i = strict + 1;
    while args.get(i).map(String::as_str) == Some("--mcp-config") {
        let value = args
            .get(i + 1)
            .cloned()
            .unwrap_or_else(|| panic!("--mcp-config at index {i} without a value: {args:?}"));
        values.push(value);
        i += 2;
    }
    (strict, values)
}

/// One recorded run: spawn the compiled binary with `flag_args` plus a prompt,
/// MOCK_RECORD_ARGS pointing at `record`, and `XDG_CONFIG_HOME` at `config`
/// (None = ambient). Returns the decoded argv.
fn run_recorded(
    flag_args: &[&str],
    record: &std::path::Path,
    config: Option<&std::path::Path>,
) -> Vec<String> {
    let mut cmd = claude_print();
    for flag in flag_args {
        cmd.arg(flag);
    }
    cmd.arg("test prompt");
    cmd.env("MOCK_RECORD_ARGS", record);
    if let Some(config) = config {
        cmd.env("XDG_CONFIG_HOME", config);
    }
    let out = run(&mut cmd, BUDGET);
    assert_eq!(
        out.code,
        Some(0),
        "recorded run {flag_args:?}: expected exit 0\nstdout:\n{}\nstderr:\n{}",
        out.stdout,
        out.stderr
    );
    read_recorded_argv(record)
}

/// Non-empty `--mcp-config` → the child argv carries exactly
/// `--strict-mcp-config --mcp-config <e1> --mcp-config <e2>` in entry order —
/// a path entry and an inline-JSON entry both forwarded verbatim — positioned
/// after the relay `--settings=` and before the forwarded `--model`.
#[test]
fn mcp_config_forwards_strict_flag_plus_one_pair_per_entry_in_order() {
    let dir = TempDir::new().unwrap();
    let record = dir.path().join("child_argv");
    let inline_json = r#"{"mcpServers":{"fs":{"command":"ls"}}}"#;

    let args = run_recorded(
        &[
            "--mcp-config",
            "/tmp/first-mcp.json",
            "--mcp-config",
            inline_json,
        ],
        &record,
        None,
    );

    let (strict, values) = mcp_forwarding_segment(&args);
    assert_eq!(
        values,
        ["/tmp/first-mcp.json".to_string(), inline_json.to_string()],
        "entries must forward in entry order, verbatim: {args:?}"
    );
    // The exact window, flag-for-flag and value-for-value.
    assert_eq!(
        &args[strict..strict + 5],
        &[
            "--strict-mcp-config".to_string(),
            "--mcp-config".to_string(),
            "/tmp/first-mcp.json".to_string(),
            "--mcp-config".to_string(),
            inline_json.to_string(),
        ],
        "the mcp segment must be exactly strict + one pair per entry: {args:?}"
    );
    // Position: immediately after the relay --settings=<temp>, immediately
    // before the first forwarded claude arg (--model).
    assert!(
        args[strict - 1].starts_with("--settings="),
        "the segment must follow the relay --settings=, got {:?}",
        args[strict - 1]
    );
    assert_eq!(
        args[strict + 5],
        "--model",
        "the segment must precede the forwarded --model, got {:?}",
        args[strict + 5]
    );
}

/// Repetition, the comma delimiter, and the `=`-joined spelling are one
/// surface: all three yield the same entry list and a byte-identical argv
/// from `--strict-mcp-config` onward (the relay `--settings=` path differs
/// per run by construction — it is a fresh temp dir each spawn).
#[test]
fn mcp_config_comma_delimited_and_equals_spellings_match_repeated() {
    let dir = TempDir::new().unwrap();
    let record = dir.path().join("child_argv");

    let repeated = run_recorded(
        &["--mcp-config", "/a.json", "--mcp-config", "/b.json"],
        &record,
        None,
    );
    let comma = run_recorded(&["--mcp-config", "/a.json,/b.json"], &record, None);
    let equals = run_recorded(&["--mcp-config=/a.json,/b.json"], &record, None);

    let (r_pos, r_vals) = mcp_forwarding_segment(&repeated);
    let (c_pos, c_vals) = mcp_forwarding_segment(&comma);
    let (e_pos, e_vals) = mcp_forwarding_segment(&equals);
    assert_eq!(
        r_vals,
        ["/a.json".to_string(), "/b.json".to_string()],
        "repeated spelling: {repeated:?}"
    );
    assert_eq!(
        c_vals, r_vals,
        "comma spelling must match repeated: {comma:?}"
    );
    assert_eq!(
        e_vals, r_vals,
        "=-joined spelling must match repeated: {equals:?}"
    );
    assert_eq!(
        &comma[c_pos..],
        &repeated[r_pos..],
        "comma spelling must yield a byte-identical tail from the strict flag on"
    );
    assert_eq!(
        &equals[e_pos..],
        &repeated[r_pos..],
        "=-joined spelling must yield a byte-identical tail from the strict flag on"
    );
}

/// No `--mcp-config` on the invocation → neither `--strict-mcp-config` nor
/// `--mcp-config` appears in the child argv (the empty list forwards nothing;
/// the child's own default MCP resolution stays in force).
#[test]
fn absent_mcp_config_omits_both_mcp_flags_from_child_argv() {
    let dir = TempDir::new().unwrap();
    let record = dir.path().join("child_argv");

    let args = run_recorded(&[], &record, None);

    assert!(
        args.iter().any(|a| a.starts_with("--settings=")),
        "relay --settings= must be forwarded (recording sanity), got: {args:?}"
    );
    assert!(
        !args.iter().any(|a| a == "--strict-mcp-config"),
        "--strict-mcp-config must be OMITTED without --mcp-config, got: {args:?}"
    );
    assert!(
        !args.iter().any(|a| a == "--mcp-config"),
        "--mcp-config must be OMITTED without the flag, got: {args:?}"
    );
}

/// `Config::load_or_default`, positive direction: a config file that loads —
/// and actively applies two of its four keys — leaves the `--mcp-config`
/// segment byte-identical. The `--model` value moving from the built-in
/// default to the config value proves the file was genuinely read and
/// tiered, so the unchanged segment is non-interaction, not a skipped load.
#[test]
fn mcp_config_segment_is_independent_of_the_config_file() {
    let empty = setup_config_content("");
    let active =
        setup_config_content("[defaults]\nmodel = \"claude-opus-4-8\"\ninherit_hooks = false\n");
    let dir = TempDir::new().unwrap();
    let record = dir.path().join("child_argv");

    let flags = &["--mcp-config", "/a.json", "--mcp-config", "/b.json"];
    let without_config = run_recorded(flags, &record, Some(empty.path()));
    let with_config = run_recorded(flags, &record, Some(active.path()));

    let (bare_pos, bare_vals) = mcp_forwarding_segment(&without_config);
    let (cfg_pos, cfg_vals) = mcp_forwarding_segment(&with_config);
    assert_eq!(
        cfg_vals, bare_vals,
        "the entry list must not tier: {with_config:?}"
    );
    assert_eq!(
        &with_config[cfg_pos..cfg_pos + 5],
        &without_config[bare_pos..bare_pos + 5],
        "the mcp segment must be byte-identical with a loaded config: {with_config:?}"
    );

    // The config file WAS loaded and applied on the same run: the model moved
    // off the built-in default, and isolation mode inserted --setting-sources=
    // ahead of the segment (the segment is content-anchored, not index-pinned).
    let model_of = |args: &[String]| {
        args.iter()
            .position(|a| a == "--model")
            .map(|i| args[i + 1].clone())
            .unwrap_or_else(|| panic!("no --model forwarded in {args:?}"))
    };
    assert_eq!(
        model_of(&without_config),
        "claude-sonnet-4-6",
        "empty config: the built-in default model must be forwarded"
    );
    assert_eq!(
        model_of(&with_config),
        "claude-opus-4-8",
        "active config: defaults.model must win over the built-in default"
    );
    assert!(
        with_config.iter().any(|a| a == "--setting-sources="),
        "active config: inherit_hooks=false must apply on the same run, got: {with_config:?}"
    );
    assert!(
        !without_config.iter().any(|a| a == "--setting-sources="),
        "empty config: isolation must be off, got: {without_config:?}"
    );
}

/// `Config::load_or_default`, negative direction: there is no TOML spelling
/// for the setting. An `mcp_config` key inside `[defaults]` is rejected by
/// the closed-world schema (exit 2, unknown field naming the four real keys),
/// and the rejection fires with `--mcp-config` present on the very same
/// invocation — the flag neither rescues nor bypasses the config step, and a
/// garbage-TOML config fails identically with the flag along for the ride.
#[test]
fn mcp_config_key_in_defaults_is_rejected_with_the_flag_present() {
    for poison in ["[defaults]\nmcp_config = [\"/a.json\"]\n", "[[\n"] {
        let config = setup_malformed_config(poison);
        let mut cmd = claude_print();
        cmd.arg("--mcp-config")
            .arg("/on-the-cli.json")
            .arg("test prompt");
        cmd.env("XDG_CONFIG_HOME", config.path());

        let out = run(&mut cmd, BUDGET);
        assert_eq!(
            out.code,
            Some(2),
            "poison {poison:?} with --mcp-config present: expected exit 2\n\
             stdout:\n{}\nstderr:\n{}",
            out.stdout,
            out.stderr
        );
        assert!(
            out.stdout.is_empty(),
            "config errors write nothing to stdout, got:\n{}",
            out.stdout
        );
        assert!(
            out.stderr.contains("invalid config:"),
            "the shared config-error prefix must lead the message: {}",
            out.stderr
        );
    }

    // The closed-world tier specifically: the mcp_config key is named and the
    // four real keys are listed (text mode renders the full parse error).
    let config = setup_malformed_config("[defaults]\nmcp_config = [\"/a.json\"]\n");
    let mut cmd = claude_print();
    cmd.arg("--mcp-config")
        .arg("/on-the-cli.json")
        .arg("test prompt");
    cmd.env("XDG_CONFIG_HOME", config.path());
    let out = run(&mut cmd, BUDGET);
    for needle in [
        "unknown field",
        "`mcp_config`",
        "`inherit_hooks`",
        "`model`",
        "`max_turns`",
        "`timeout_secs`",
    ] {
        assert!(
            out.stderr.contains(needle),
            "closed-world rejection must contain {needle}: {}",
            out.stderr
        );
    }
}

/// `--mcp-config` with no value is a clap usage error (exit 2) — and because
/// `Cli::parse()` answers before `main()`'s config step runs, the usage error
/// wins even when the discovered config is garbage: proof the flag's own
/// error surface sits entirely in front of `Config::load_or_default`.
#[test]
fn mcp_config_without_a_value_is_a_usage_error_before_the_config_step() {
    let config = setup_malformed_config("[[\n");
    let mut cmd = claude_print();
    cmd.arg("--mcp-config");
    cmd.env("XDG_CONFIG_HOME", config.path());

    let out = run(&mut cmd, BUDGET);
    assert_eq!(
        out.code,
        Some(2),
        "missing value: expected clap usage exit 2\nstdout:\n{}\nstderr:\n{}",
        out.stdout,
        out.stderr
    );
    assert!(
        out.stderr
            .contains("a value is required for '--mcp-config <MCP_CONFIG>'"),
        "the clap usage error must name the flag: {}",
        out.stderr
    );
    assert!(
        !out.stderr.contains("invalid config:"),
        "the poisoned discovered config must NOT be reached: {}",
        out.stderr
    );
}

// ── --check --clean: orphaned temp-dir sweep (claudepr-591cd6c1) ────────────
//
// The orphan contract is docs/notes/clean-contract.md: a crashed session
// leaves its `claude-print-<pid>-<rand>` temp dir behind, check mode scans
// the process temp dir for such directories aged ≥ 1 hour (mtime), warns —
// and only with `--clean` removes them, failing the check when a *requested*
// removal fails. These tests drive the compiled binary against a controlled
// `TMPDIR` so the scan sees exactly the fixture, not the host's real temp
// dir. `TMPDIR` also relocates the probe table's mkfifo row harmlessly; the
// automatic ordinary-invocation sweep is suppressed on `--check` runs, so
// the report is the single description of what happened to the fixture.

/// Set a path's mtime to `target` (futimens through an owned fd — works on
/// directories the test process owns; same helper shape as the `src/check.rs`
/// and `src/hook.rs` unit tests).
fn set_mtime(path: &std::path::Path, target: SystemTime) {
    let f = std::fs::File::open(path).expect("open for set_times");
    let times = std::fs::FileTimes::new().set_modified(target);
    f.set_times(times).expect("set_times");
}

/// Two hours ago: comfortably past the one-hour scan threshold, and stale
/// enough that `{:.1}h` formatting renders the pinned `2.0h`.
fn two_hours_ago() -> SystemTime {
    SystemTime::now() - Duration::from_secs(2 * 3600)
}

/// Create a stale orphan with payload — a nested dir and a file inside, both
/// of which must go with the directory (§6 "Partial contents").
fn stale_orphan(dir: &std::path::Path, name: &str) -> std::path::PathBuf {
    let orphan = dir.join(name);
    std::fs::create_dir_all(orphan.join("inner")).expect("create orphan");
    std::fs::write(orphan.join("inner/stop.fifo"), b"stale").expect("write payload");
    set_mtime(&orphan, two_hours_ago());
    orphan
}

/// Run the binary with this fixture as its whole process temp dir.
fn run_check_clean(extra_args: &[&str], dir: &std::path::Path) -> Outcome {
    let mut cmd = claude_print();
    cmd.args(["--check"]).args(extra_args);
    cmd.env("TMPDIR", dir);
    run(&mut cmd, BUDGET)
}

#[test]
fn check_clean_removes_stale_orphans_and_preserves_everything_else() {
    let tmp = TempDir::new().unwrap();
    let dir = tmp.path();
    let orphan = stale_orphan(dir, "claude-print-111-stale");
    let fresh = dir.join("claude-print-222-fresh");
    std::fs::create_dir(&fresh).unwrap();
    std::fs::write(fresh.join("settings.json"), b"{}").unwrap();
    let unrelated = dir.join("unrelated-old");
    std::fs::create_dir(&unrelated).unwrap();
    set_mtime(&unrelated, two_hours_ago());
    let stale_file = dir.join("claude-print-999-stale-file");
    std::fs::write(&stale_file, b"not a directory").unwrap();
    set_mtime(&stale_file, two_hours_ago());

    let out = run_check_clean(&["--clean"], dir);

    assert_eq!(
        out.code,
        Some(0),
        "removal of the one stale orphan must pass\nstdout:\n{}\nstderr:\n{}",
        out.stdout,
        out.stderr
    );
    let cleaned = format!(
        "CLEANED: removed orphaned temp dir {} (2.0h old)",
        orphan.display()
    );
    assert!(
        out.stdout.contains(&cleaned),
        "the CLEANED line must name the path and age; stdout:\n{}",
        out.stdout
    );
    assert!(
        out.stdout.contains("All checks passed."),
        "a successful clean must not flip the verdict; stdout:\n{}",
        out.stdout
    );
    assert!(
        !orphan.exists(),
        "the stale orphan must be removed with its contents"
    );
    assert!(
        fresh.exists() && fresh.join("settings.json").exists(),
        "a fresh claude-print dir is never a candidate"
    );
    assert!(
        unrelated.exists(),
        "an old dir without the prefix is never a candidate"
    );
    assert!(
        stale_file.exists(),
        "a claude-print-* FILE is not a directory, so never a candidate"
    );
}

#[test]
fn check_without_clean_warns_and_preserves_the_orphan() {
    let tmp = TempDir::new().unwrap();
    let dir = tmp.path();
    let orphan = stale_orphan(dir, "claude-print-111-stale");

    let out = run_check_clean(&[], dir);

    assert_eq!(
        out.code,
        Some(0),
        "warn-only findings never fail the check\nstdout:\n{}\nstderr:\n{}",
        out.stdout,
        out.stderr
    );
    let warned = format!(
        "WARNING: found orphaned temp dir {} (2.0h old) — run rm -rf to clean up",
        orphan.display()
    );
    assert!(
        out.stdout.contains(&warned),
        "plain --check must warn with the cleanup hint; stdout:\n{}",
        out.stdout
    );
    assert!(
        !out.stdout.contains("CLEANED:"),
        "without --clean nothing is removed, so nothing is CLEANED; stdout:\n{}",
        out.stdout
    );
    assert!(
        orphan.exists() && orphan.join("inner/stop.fifo").exists(),
        "plain --check preserves the orphan"
    );
}

#[test]
fn check_clean_rerun_is_idempotent() {
    let tmp = TempDir::new().unwrap();
    let dir = tmp.path();
    let orphan = stale_orphan(dir, "claude-print-111-stale");

    let first = run_check_clean(&["--clean"], dir);
    assert_eq!(
        first.code,
        Some(0),
        "first run removes the orphan\nstdout:\n{}\nstderr:\n{}",
        first.stdout,
        first.stderr
    );
    assert!(
        first.stdout.contains("CLEANED:"),
        "first run reports the removal; stdout:\n{}",
        first.stdout
    );

    let second = run_check_clean(&["--clean"], dir);
    assert_eq!(
        second.code,
        Some(0),
        "second run finds nothing and passes\nstdout:\n{}\nstderr:\n{}",
        second.stdout,
        second.stderr
    );
    assert!(
        !second.stdout.contains("CLEANED:") && !second.stdout.contains("WARNING:"),
        "second run must be a silent no-op; stdout:\n{}",
        second.stdout
    );
    assert!(
        !orphan.exists(),
        "the orphan removed by the first run stays gone"
    );
}

#[test]
fn check_clean_failed_removal_fails_the_check() {
    if unsafe { libc::geteuid() } == 0 {
        // Root removes through mode 500, so the scenario cannot be built
        // (same posture as the permission scenarios in
        // tests/pretrust_cwd_contract.rs).
        return;
    }
    use std::os::unix::fs::PermissionsExt;

    let tmp = TempDir::new().unwrap();
    let dir = tmp.path();
    let orphan = stale_orphan(dir, "claude-print-111-locked");
    // Deny write on the orphan AFTER its mtime is set (futimens needs the
    // owner's access) so the child's remove_dir_all fails on the contents.
    std::fs::set_permissions(&orphan, std::fs::Permissions::from_mode(0o500)).unwrap();

    let out = run_check_clean(&["--clean"], dir);

    // Restore before the TempDir drop — a 0o500 dir cannot be removed, and
    // an assert below may yet fail.
    std::fs::set_permissions(&orphan, std::fs::Permissions::from_mode(0o700)).unwrap();

    assert_eq!(
        out.code,
        Some(2),
        "a failed *requested* removal is a failed check\nstdout:\n{}\nstderr:\n{}",
        out.stdout,
        out.stderr
    );
    assert!(
        out.stdout.contains(&format!(
            "WARNING: failed to remove orphaned temp dir {}",
            orphan.display()
        )),
        "the failure line must name the path; stdout:\n{}",
        out.stdout
    );
    assert!(
        out.stderr.contains("One or more checks FAILED."),
        "the verdict flips on stderr; stderr:\n{}",
        out.stderr
    );
    assert!(
        orphan.exists(),
        "a failed removal leaves the directory in place for the next run"
    );
}

#[test]
fn check_clean_with_no_orphans_is_silent() {
    let tmp = TempDir::new().unwrap();
    let dir = tmp.path();

    let out = run_check_clean(&["--clean"], dir);

    assert_eq!(
        out.code,
        Some(0),
        "no findings, no failure\nstdout:\n{}\nstderr:\n{}",
        out.stdout,
        out.stderr
    );
    assert!(
        !out.stdout.contains("CLEANED:") && !out.stdout.contains("WARNING:"),
        "silence is the no-findings signal; stdout:\n{}",
        out.stdout
    );
    assert!(
        out.stdout.contains("All checks passed."),
        "the verdict is unchanged; stdout:\n{}",
        out.stdout
    );
}

#[test]
fn clean_without_check_is_a_usage_error_removing_nothing() {
    let tmp = TempDir::new().unwrap();
    let dir = tmp.path();
    let orphan = stale_orphan(dir, "claude-print-111-stale");

    let mut cmd = claude_print();
    cmd.arg("--clean");
    cmd.env("TMPDIR", dir);
    let out = run(&mut cmd, BUDGET);

    assert_eq!(
        out.code,
        Some(2),
        "clap rejects --clean without --check with a usage exit 2\nstdout:\n{}\nstderr:\n{}",
        out.stdout,
        out.stderr
    );
    assert!(
        out.stdout.is_empty(),
        "the rejection is a parse error: no report, no scan; stdout:\n{}",
        out.stdout
    );
    assert!(
        out.stderr.contains("required arguments were not provided")
            && out.stderr.contains("--check"),
        "the usage error must name the --check requirement; stderr:\n{}",
        out.stderr
    );
    assert!(
        orphan.exists(),
        "nothing is removed: the parse error answers before any scan runs"
    );
}
