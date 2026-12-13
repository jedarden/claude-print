use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::io::IntoRawFd;
use std::sync::atomic::{AtomicI32, Ordering};
use std::thread;
use std::time::Duration;

fn main() {
    // Test fixture: when MOCK_RECORD_ARGS points at a path, dump the full argv
    // this process received (NUL-separated, mirroring /proc/<pid>/cmdline) so
    // integration tests can assert on the exact flags claude-print forwarded to
    // the child — e.g. whether `--setting-sources=` is present. Written FIRST so
    // it fires even under MOCK_SILENT / MOCK_EXIT_BEFORE_STOP.
    //
    // SKIPPED for the `--version` probe: claude-print resolves the child version
    // by running `<bin> --version` both before spawning the session child AND
    // again on the error-exit path (main.rs re-resolves it to render the error
    // result). Recording a `--version` call would overwrite the real child's
    // argv with just `[mock, --version]`, so the only argv we ever record is the
    // actual session child's. mock_claude is test-only, so MOCK_RECORD_ARGS is
    // never set in production.
    let is_version_probe = std::env::args().nth(1).as_deref() == Some("--version");
    if !is_version_probe {
        if let Ok(path) = std::env::var("MOCK_RECORD_ARGS") {
            let mut bytes: Vec<u8> = Vec::new();
            for arg in std::env::args() {
                bytes.extend_from_slice(arg.as_bytes());
                bytes.push(0);
            }
            let _ = std::fs::write(&path, &bytes);
        }
    }

    // MOCK_RECORD_ENV=<path> (claudepr-bfe97ce4): dump this process's full
    // environment (NUL-separated KEY=VALUE entries, mirroring
    // /proc/self/environ) so integration tests can assert on the exact
    // environment the session child received — e.g. that an inherited
    // CLAUDE_CONFIG_DIR was scrubbed by pty.rs before exec, while the forced
    // variables did arrive. mock_claude IS the child, so vars_os() here is
    // precisely the environment claude-print built. Skipped for the
    // `--version` probe for the same reason MOCK_RECORD_ARGS is.
    if !is_version_probe {
        if let Ok(path) = std::env::var("MOCK_RECORD_ENV") {
            let mut bytes: Vec<u8> = Vec::new();
            for (key, value) in std::env::vars_os() {
                bytes.extend_from_slice(key.as_bytes());
                bytes.push(b'=');
                bytes.extend_from_slice(value.as_bytes());
                bytes.push(0);
            }
            let _ = std::fs::write(&path, &bytes);
        }
    }

    // MOCK_USER_HOOK_MARKER=<path> (claudepr-41ba7be2): simulate a hook defined
    // in the user's `~/.claude/settings.json` with a filesystem side effect.
    // Real Claude Code loads the standard settings sources (user/project/local)
    // only when `--setting-sources` is NOT constrained, so a hook defined there
    // fires in default (inherited) mode and does not fire in isolation mode
    // (`--setting-sources=`, the verified OQ-2 spelling). mock-claude models
    // that measured contract directly: when the knob is set and the argv does
    // NOT carry any `--setting-sources` spelling, write the marker file — the
    // binary_e2e tests then assert fired/not-fired per mode. Written FIRST so
    // it fires even under MOCK_SILENT / MOCK_EXIT_BEFORE_STOP (a SessionStart-
    // shaped hook runs at startup regardless of what happens later). Skipped
    // for the `--version` probe for the same reason MOCK_RECORD_ARGS is: the
    // probe is not a session.
    //
    // NB: the always-forwarded relay `--settings=` does not match the
    // `--setting-sources` prefix (next char is `=` vs `-s`), so the relay
    // settings never count as source suppression.
    if !is_version_probe {
        if let Ok(marker) = std::env::var("MOCK_USER_HOOK_MARKER") {
            let setting_sources_constrained =
                std::env::args().any(|a| a.starts_with("--setting-sources"));
            if !setting_sources_constrained {
                let _ = std::fs::write(&marker, b"user hook fired");
            }
        }
    }

    // Discover the stop FIFO path. mock-claude simulates the Stop hook that real
    // claude fires — it does not execute hooks, so it writes the Stop payload to
    // the fifo directly. claude-print never passes the fifo path in the child
    // argv; instead derive it from `--settings=<dir>/settings.json` (the fifo is
    // the `stop.fifo` sibling in the same temp dir — exactly the relationship the
    // installed hook.sh relies on, since its fifo path is baked in at install
    // time from this same dir). Falls back to positional arg 1 for the legacy
    // direct-spawn mode (test_pty_spawns_tty), which passes the fifo as its sole
    // arg with no --settings. NB: `--setting-sources=` does NOT match the
    // `--settings=` prefix (the next char is `-`, not `s`), so isolation mode is
    // unaffected.
    //
    // bf-5206: `--settings=` is present iff claude-print spawned us. We branch on
    // that to make the mock faithful to real Claude Code in driven mode — emit the
    // first-run trust dialog and fire Stop only AFTER the prompt is received —
    // while leaving the legacy direct-spawn mode (a raw FIFO round-trip with no
    // startup sequencer) firing Stop immediately.
    let settings_arg: Option<String> =
        std::env::args().find_map(|a| a.strip_prefix("--settings=").map(|s| s.to_string()));
    // Preserve the exact file the child received before claude-print cleans
    // its temporary relay directory at the end of the invocation.
    if let (Some(settings), Ok(destination)) =
        (&settings_arg, std::env::var("MOCK_RECORD_SETTINGS"))
    {
        let _ = std::fs::copy(settings, destination);
    }
    let driven_by_claude_print = settings_arg.is_some();
    let fifo_path: Option<String> = settings_arg
        .as_ref()
        .map(|s| {
            std::path::Path::new(s)
                .parent()
                .map(|d| d.join("stop.fifo").to_string_lossy().into_owned())
                .unwrap_or_default()
        })
        .or_else(|| std::env::args().nth(1));

    // ── Env var controls ──────────────────────────────────────────────────────
    let mock_silent = env_flag("MOCK_SILENT");
    let mock_exit_before_stop = env_flag("MOCK_EXIT_BEFORE_STOP");
    let mock_delay_stop_ms: u64 = env_u64("MOCK_DELAY_STOP", 0);
    // claudepr-33fdf4ed: MOCK_EARLY_JSONL=1 writes the transcript JSONL the
    // moment the prompt arrives, BEFORE the Stop payload — as real claude
    // does (events land in the transcript while the turn is still running;
    // the default fixture order writes everything at Stop). Paired with
    // MOCK_DELAY_STOP — re-applied between the early write and the Stop
    // write, see below — the session is held open past claude-print's
    // stream-json first-output deadline WITH transcript events already
    // flowing: exactly the shape that deadline must tolerate, and exactly
    // the shape its old unconditional firing got wrong. Not combined with
    // MOCK_DELAY_JSONL (that delays the write PAST Stop, the opposite
    // ordering) or MOCK_APPEND_ON_TERM (whose arming site is the skipped
    // late write).
    let mock_early_jsonl = env_flag("MOCK_EARLY_JSONL");
    // bf-5206: the trust dialog is ON by default in claude-print-driven mode —
    // real Claude Code shows a first-run trust prompt, and claude-print's startup
    // scanner needs those keywords to reach PROMPT_INJECTED. MOCK_TRUST_DIALOG=0
    // disables it explicitly. (env_bool_default, not env_flag, so unset ⇒ on.)
    let mock_trust_dialog = env_bool_default("MOCK_TRUST_DIALOG", true);
    let mock_trust_wording = std::env::var("MOCK_TRUST_WORDING").unwrap_or_default();
    // MOCK_TRUST_FROM_CLAUDE_JSON=1 (claudepr-bd36930d): model the child-side
    // trust read. Real Claude Code renders the one-time trust dialog only when
    // the working directory is not yet trusted, and it reads trust ONLY from
    // ~/.claude.json (`projects[<resolved cwd>].hasTrustDialogAccepted == true`)
    // — never from --settings, which is exactly why claude-print's
    // --pretrust-cwd writes that file before spawning. With the knob set the
    // mock honors the same file through a real JSON parse (see
    // cwd_pretrusted_in_claude_json): a cwd marked trusted skips the dialog
    // entirely — the run goes straight to the prompt wait, like a trusted real
    // claude — and anything else still renders it. Unset leaves the legacy
    // always-dialog behavior every pre-existing scenario relies on. Pair with
    // MOCK_TRUST_WORDING=unresolvable for a non-vacuous A/B: an unresolvable
    // dialog forces the driver's exit-2 refusal, so "no flag → exit 2,
    // --pretrust-cwd → exit 0" proves the dialog was suppressed by the trust
    // file and by nothing else.
    let mock_trust_from_claude_json = env_flag("MOCK_TRUST_FROM_CLAUDE_JSON");
    let mock_unknown_probe = env_flag("MOCK_UNKNOWN_PROBE");
    let mock_response =
        std::env::var("MOCK_RESPONSE").unwrap_or_else(|_| "Hello from mock_claude".to_string());
    let omit_transcript_path = env_flag("MOCK_OMIT_TRANSCRIPT_PATH");
    let omit_last_message = env_flag("MOCK_OMIT_LAST_MESSAGE");
    // claudepr-f3ed858a: sparse-payload knobs. All Stop payload fields are
    // optional for forward compatibility (docs/notes/hook-design.md "Sparse Stop
    // Payloads"), and claude-print must degrade on every sparse shape:
    //   * MOCK_OMIT_SESSION_ID / MOCK_OMIT_CWD: drop the field the derivation
    //     fallback needs, making transcript-path derivation impossible. With
    //     last_assistant_message still present the run must degrade to a
    //     payload-text success; without it, to the bounded setup error.
    //   * MOCK_WRITE_DERIVED_JSONL: write the transcript at the path DERIVED
    //     from session_id + cwd (the path claude-print must reconstruct when
    //     transcript_path is absent). Lets a test prove derivation found the
    //     real file — transcript-sourced text with non-zero usage — rather than
    //     silently passing via the last_assistant_message fallback. Requires
    //     session_id + cwd (it names the file); ignored without them.
    //   * MOCK_UNKNOWN_FIELDS: append fields claude-print has never heard of
    //     (scalar + nested object), pinning that forward-compatible payloads are
    //     processed, not rejected.
    let omit_session_id = env_flag("MOCK_OMIT_SESSION_ID");
    let omit_cwd = env_flag("MOCK_OMIT_CWD");
    let write_derived_jsonl = env_flag("MOCK_WRITE_DERIVED_JSONL");
    let unknown_fields = env_flag("MOCK_UNKNOWN_FIELDS");
    // bf-3isy: make mock_claude honor the transcript_path it reports. Real
    // claude writes a transcript JSONL file at this path; until now mock_claude
    // only sent `last_assistant_message` inline over the Stop FIFO, so the retry
    // loop in src/transcript.rs always exhausted and fell back — leaving AS-6
    // (Stop-before-JSONL race) with zero coverage and the stream-json live
    // reader (bf-5vm) with nothing to tail.
    //
    // MOCK_DELAY_JSONL=<ms>: write the transcript file <ms> AFTER the Stop FIFO
    // payload is sent, simulating the race where Claude fires Stop before
    // flushing the transcript — exactly what read_transcript's 40×50ms retry
    // loop exists to absorb.
    // MOCK_IS_ERROR=1: stamp the result event with is_error:true (maps to
    // Session::run's exit-1 AssistantError path).
    //
    // MOCK_STOP_BEFORE_INJECT=1 (bf-3i07): fire the Stop hook immediately, with
    // NO trust-dialog output and NO delay — before claude-print's startup
    // scanner can reach PROMPT_INJECTED. This is the EC-7 fixture: a response to
    // a prompt that was never sent. Real Claude Code is prevented from this by
    // EC-11 (pty.rs unsets CLAUDE_CODE_SESSION_ID before execvp); this fixture
    // simulates the leak that the EC-7 backstop in session.rs guards against.
    //
    // OUT OF SCOPE (follow-up): MOCK_TURNS, MOCK_UNKNOWN_EVENT_TYPE,
    // MOCK_UNKNOWN_USAGE_FIELDS — the plan's full MOCK_* matrix is intentionally
    // not implemented here; this bead only adds the minimum (file write + delay
    // + is_error) to unblock AS-6.
    let mock_delay_jsonl_ms: u64 = env_u64("MOCK_DELAY_JSONL", 0);
    let mock_is_error = env_flag("MOCK_IS_ERROR");
    let mock_stop_before_inject = env_flag("MOCK_STOP_BEFORE_INJECT");

    // claudepr-8dcf53ce: MOCK_EXTRA_STOPS=<n> re-fires the Stop hook n extra
    // times after the normal payload + transcript sequence — the degraded-run
    // shape measured on claude 2.1.270, where permission-denied headless tool
    // runs produced an extra Stop firing (docs/notes/hook-design.md "Stop
    // Firing Frequency"). Firing 1 duplicates the real payload byte-for-byte
    // (the same turn re-fired); later firings are spurious phantom turns. See
    // the firing loop near the end of main for the exact payload shapes.
    let mock_extra_stops: u64 = env_u64("MOCK_EXTRA_STOPS", 0);

    // MOCK_ECHO_PROMPT=1 (claudepr-29abb756): answer with the prompt that was
    // actually injected instead of MOCK_RESPONSE. The pool isolation tests
    // need prompt cross-contamination to be OBSERVABLE: with the knob set each
    // driven session's answer is the exact text between the bracketed-paste
    // markers, so a caller that somehow received another caller's prompt —
    // across sequential drives or concurrent pooled workers — emits the wrong
    // words and fails the isolation assertion instead of passing silently.
    // Empty when no complete envelope arrived (legacy direct-spawn mode never
    // injects one); the knob is only meaningful in claude-print-driven mode.
    let echo_prompt = env_flag("MOCK_ECHO_PROMPT");

    // MOCK_IGNORE_TERM_HUP: survive the daemon's teardown instead of ending at
    // the first signal or terminal hangup. Installs SIG_IGN for SIGTERM (what
    // pool teardown sends the worker's whole process group) and SIGHUP (what
    // the kernel delivers to the session leader when teardown closes the PTY
    // master). A pool worker at rest sits in wait_for_prompt, and the master
    // close is what ends that wait — so the block below is what keeps the
    // process alive for destroy_worker's full SIGTERM grace and SIGKILL
    // escalation. Only tests that must land signals inside the teardown
    // window set this; unset leaves every other test's behavior untouched.
    let mock_ignore_term_hup = env_flag("MOCK_IGNORE_TERM_HUP");
    if mock_ignore_term_hup {
        unsafe {
            libc::signal(libc::SIGTERM, libc::SIG_IGN);
            libc::signal(libc::SIGHUP, libc::SIG_IGN);
        }
    }

    // Handle --version before MOCK_SILENT so version resolution works in tests
    // This is needed because Session::run() resolves the version before spawning
    // the PTY child, and we need the timeout path to work correctly.
    let args: Vec<String> = std::env::args().collect();
    if args.len() > 1 && args[1] == "--version" {
        println!("mock-claude-version-1.0.0");
        std::process::exit(0);
    }

    // MOCK_TRAP_SIGINT_REPORT=<path> (claudepr-1472789b): the mock-child fixture
    // for HR-8 SIGINT-forwarding coverage. Installs a SIGINT trap, reports
    // `ready` to <path>, and blocks forever. When SIGINT arrives, the handler
    // appends `sigint` to the same file and _exit(130)s — positive, in-child
    // evidence that the driver forwarded the signal AS SIGINT (a SIGTERM or
    // SIGKILL mis-forward would kill the mock with no marker and a different
    // wait status). Placed after `--version` (version probes must keep working
    // with the knob set) and before MOCK_SILENT; the scenarios that use this
    // knob never set another, so the ordering between them is unobservable.
    if let Ok(path) = std::env::var("MOCK_TRAP_SIGINT_REPORT") {
        // Pre-open the report file so the signal handler only ever needs
        // write(2): open(2) is not async-signal-safe, so the fd must exist —
        // and `ready` must be written — before the trap is armed.
        let file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&path)
            .unwrap_or_else(|e| panic!("mock-claude: cannot create {path}: {e}"));
        let fd = file.into_raw_fd();
        SIGINT_REPORT_FD.store(fd, Ordering::Relaxed);
        // SAFETY: signal(2) installs the trap above; nothing else runs first.
        // Raw libc rather than nix: the trap needs only signal(2)/write(2), and
        // mock_claude keeps its dependency surface at libc (plus serde_json for
        // the MOCK_TRUST_FROM_CLAUDE_JSON trust read). CI builds it via
        // `cargo build -p mock-claude`.
        unsafe {
            libc::signal(
                libc::SIGINT,
                sigint_trap_handler as *const () as libc::sighandler_t,
            );
        }
        let ready = b"ready\n";
        // SAFETY: plain write(2) to the fd just opened.
        unsafe {
            libc::write(fd, ready.as_ptr() as *const libc::c_void, ready.len());
        }
        loop {
            thread::sleep(Duration::from_secs(3600));
        }
    }

    // MOCK_TRAP_TERM_REPORT=<path> (claudepr-f49a9797): the session-teardown
    // counterpart of MOCK_TRAP_SIGINT_REPORT. Installs a SIGTERM trap, reports
    // `ready` to <path>, and blocks forever. When SIGTERM arrives, the handler
    // appends `sigterm` to the same file and returns — the mock deliberately
    // survives the signal, so positive in-child evidence exists that the
    // session driver's teardown (SIGTERM, 2 s grace, then SIGKILL) delivered
    // the signal. A driver that SIGKILLs without the grace kills the mock with
    // the marker absent; one that never signals at all leaves it alive.
    if let Ok(path) = std::env::var("MOCK_TRAP_TERM_REPORT") {
        // Pre-open the report file so the signal handler only ever needs
        // write(2): open(2) is not async-signal-safe, so the fd must exist —
        // and `ready` must be written — before the trap is armed.
        let file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&path)
            .unwrap_or_else(|e| panic!("mock-claude: cannot create {path}: {e}"));
        let fd = file.into_raw_fd();
        TERM_REPORT_FD.store(fd, Ordering::Relaxed);
        // SAFETY: signal(2) installs the trap above; nothing else runs first.
        unsafe {
            libc::signal(
                libc::SIGTERM,
                term_trap_handler as *const () as libc::sighandler_t,
            );
        }
        let ready = b"ready\n";
        // SAFETY: plain write(2) to the fd just opened.
        unsafe {
            libc::write(fd, ready.as_ptr() as *const libc::c_void, ready.len());
        }
        loop {
            thread::sleep(Duration::from_secs(3600));
        }
    }

    // MOCK_SILENT: block forever without firing Stop (tests timeout path)
    if mock_silent {
        loop {
            thread::sleep(Duration::from_secs(3600));
        }
    }

    // Optionally emit an unknown ESC sequence (tests unknown-probe resilience)
    if mock_unknown_probe {
        print!("\x1b[999t");
        std::io::stdout().flush().ok();
    }

    // Emit the trust dialog so claude-print's startup scanner can detect the
    // dialog, dismiss it, and reach PROMPT_INJECTED — mirroring real Claude
    // Code's first-run trust prompt. Only in claude-print-driven mode; the
    // legacy direct-spawn mode (no --settings=) just round-trips the FIFO.
    // Suppressed under MOCK_STOP_BEFORE_INJECT so the Stop hook (fired below) wins
    // the race against the scanner — emitting trust keywords here would let the
    // scanner reach PROMPT_INJECTED and turn the run into a normal success instead
    // of the EC-7 leak this fixture is meant to produce.
    //
    // claudepr-fe3d3160: the dialog body mirrors claude 2.1.263, which renders
    // the REFUSING entry ("No, exit") highlighted by default. The mock then
    // applies real selection semantics (see dismiss_trust_dialog): confirming
    // whatever is highlighted picks "No, exit" and the child dies — loudly, with
    // exit 3, so any driver that regresses to a bare-CR dismissal fails the
    // whole binary e2e suite instead of passing.
    //
    // MOCK_TRUST_FROM_CLAUDE_JSON (see its parsing above): a cwd the trust file
    // marks trusted suppresses the dialog exactly as a trusted real claude is
    // suppressed — the pre-grant landed before spawn, so this gate is where the
    // pretrust e2e proof is observed. The suppressed case emits the trusted
    // welcome burst below (a silent trusted session would starve the driver's
    // idle fallback), which is what keeps this branch an either/or.
    let cwd_pretrusted = mock_trust_from_claude_json && cwd_pretrusted_in_claude_json();

    fn print_welcome_burst() {
        // Trusted-startup welcome burst (claudepr-bd36930d): real claude in an
        // already-trusted cwd renders no dialog but still paints its TUI
        // welcome — several hundred bytes of output before it waits for the
        // prompt. The driver's no-dialog idle fallback (src/startup.rs) needs
        // IDLE_THRESHOLD_BYTES (200) of output followed by a quiet gap before
        // it dismisses and injects the prompt; a totally silent trusted
        // session would instead ride the 45 s hard timeout (<200 bytes) and
        // die, which is exactly the wedge the first draft of this fixture
        // hit. The burst is deliberately dialog-classification-safe: no line
        // carries ≥2 trust keywords, no line starts with a standalone
        // yes/no (classify() would read it as a dialog entry), no confirm
        // footer, no caret — so the capture stays "no dialog on screen" and
        // the idle fallback applies. NB: the cwd is echoed faithfully; a
        // fixture path containing trust-dialog keywords would break that
        // safety — keep test working directories boring.
        let cwd = std::env::current_dir()
            .map(|dir| dir.to_string_lossy().into_owned())
            .unwrap_or_else(|_| "<unknown>".to_string());
        print!("✻ Welcome to Claude Code!\r\n\r\n");
        print!("  mock-claude research preview · v1.0.0\r\n");
        print!("  working dir: {cwd}\r\n");
        print!("  model: mock-sonnet · subscription\r\n");
        print!("\r\n");
        print!("  Type a message or /help for a list of commands.\r\n");
        print!("  /exit quits · ctrl+c interrupts the current turn.\r\n");
        print!("  Tips: use /compact to summarize the conversation history.\r\n");
        std::io::stdout().flush().ok();
    }

    // MOCK_BYPASS_DIALOG=1 (claudepr-2a2c50c2): model the measured bypass-
    // permissions warning dialog real claude 2.1.346 renders for
    // `--dangerously-skip-permissions` when its `skipDangerousModePermissionPrompt`
    // acknowledgement is NOT loaded. The measured contract this fixture pins:
    //
    //   * The dialog renders ONLY when the argv carries BOTH
    //     `--dangerously-skip-permissions` AND a `--setting-sources` constraint
    //     (isolation mode): with sources unconstrained, the user's own settings
    //     carry the acknowledgement (this box's do) and no dialog exists.
    //   * The acknowledgement loads from the `--settings` relay file even under
    //     an empty `--setting-sources=` (verified live: with the key present the
    //     dialog never renders). The read here is the same independent JSON
    //     parse MOCK_TRUST_FROM_CLAUDE_JSON applies to ~/.claude.json.
    //   * When it does render, "No, exit" is highlighted by default and Enter
    //     confirms whatever is highlighted — the same selection semantics
    //     dismiss_trust_dialog applies (claudepr-fe3d3160).
    //   * It renders LATE: measured renders land well past the startup
    //     sequencer's 400 ms idle fallback (settings + config load), so the
    //     fallback's bare CR — or the injected prompt's trailing CR once the
    //     sequencer has left its dialog-blind phases — confirms the highlighted
    //     "No, exit" and the child exits before the turn. MOCK_BYPASS_DIALOG_DELAY_MS
    //     (default 600) models that; without the delay an immediate render would
    //     let the scanner dismiss the dialog and mask the regression the knob
    //     exists to catch.
    //
    // Exit is 3 with a diagnostic, mirroring dismiss_trust_dialog's loud
    // refusal, so a driver regression fails the e2e loudly instead of passing.
    let mock_bypass_dialog = env_flag("MOCK_BYPASS_DIALOG");
    if mock_bypass_dialog && !is_version_probe {
        let argv_has_dsp = args.iter().any(|a| a == "--dangerously-skip-permissions");
        let argv_constrains_sources = args.iter().any(|a| a.starts_with("--setting-sources"));
        if argv_has_dsp && argv_constrains_sources {
            let ack_loaded = settings_arg
                .as_deref()
                .and_then(|path| std::fs::read_to_string(path).ok())
                .and_then(|content| serde_json::from_str::<serde_json::Value>(&content).ok())
                .and_then(|value| {
                    value
                        .get("skipDangerousModePermissionPrompt")
                        .and_then(|flag| flag.as_bool())
                })
                == Some(true);
            if !ack_loaded {
                // Real claude paints its TUI chrome (the welcome burst) FIRST
                // and the dialog content arrives later — that ordering IS the
                // regression: the sequencer's idle fallback fires its bare CR
                // into the empty REPL during the quiet gap, and that buffered
                // CR (or the prompt's trailing CR) confirms the highlighted
                // "No, exit" once the dialog exists. Printing the dialog into
                // total silence instead would let the scanner dismiss it
                // correctly and mask the bug this knob exists to catch.
                print_welcome_burst();
                let delay_ms = env_u64("MOCK_BYPASS_DIALOG_DELAY_MS", 600);
                if delay_ms > 0 {
                    thread::sleep(Duration::from_millis(delay_ms));
                }
                print!("WARNING: Claude Code running in Bypass Permissions mode\r\n");
                print!("\r\n");
                print!(
                    "In Bypass Permissions mode, Claude Code will not ask for your approval\r\n"
                );
                print!("before running potentially dangerous commands.\r\n");
                print!("\r\n");
                print!("\u{276f} No, exit\r\n");
                print!("  Yes, I accept\r\n");
                print!("Enter to confirm \u{b7} Esc to cancel\r\n");
                std::io::stdout().flush().ok();
                dismiss_trust_dialog();
            }
        }
    }

    if driven_by_claude_print && mock_trust_dialog && cwd_pretrusted && !mock_stop_before_inject {
        // Trusted-startup welcome burst (claudepr-bd36930d): the burst's
        // classification-safety contract lives on print_welcome_burst below —
        // the idle fallback needs ≥200 bytes then a quiet gap, and no line may
        // look like a dialog entry.
        print_welcome_burst();
    } else if driven_by_claude_print && mock_trust_dialog && !mock_stop_before_inject {
        if mock_trust_wording == "unresolvable" {
            // claudepr-3032a5f7: entries that classify as neither trusting
            // nor refusing — the future-phrasing shape pinned at the state-
            // machine level by tests/startup.rs
            // (test_unrecognised_entries_are_never_confirmed). claude-print
            // must refuse this dialog loudly (exit 2, message naming the
            // trust dialog) rather than confirm a guessed entry, so the mock
            // blocks in dismiss_trust_dialog and dies when the refusing
            // driver kills the session.
            print!("Quick safety check: trust this folder before you continue?\r\n");
            print!("\u{276f} Depart\r\n");
            print!("  Remain\r\n");
            print!("Enter to confirm \u{b7} Esc to cancel\r\n");
            std::io::stdout().flush().ok();
            dismiss_trust_dialog();
        } else {
            if mock_trust_wording == "alternate" {
                // Uses "continue" + "folder" as trust keywords
                print!("Do you want to continue and grant permission to this folder?\r\n");
            } else {
                // Standard wording uses "trust" + "Allow"
                print!("Do you trust and Allow access to this folder?\r\n");
            }
            print!("\u{276f} No, exit\r\n");
            print!("  Yes, I trust this folder\r\n");
            print!("Enter to confirm \u{b7} Esc to cancel\r\n");
            std::io::stdout().flush().ok();
            dismiss_trust_dialog();
        }
    }

    // MOCK_EXIT_BEFORE_STOP: exit without writing to the FIFO (tests child-exit-before-Stop)
    if mock_exit_before_stop {
        std::process::exit(1);
    }

    // Delay Stop if requested. Skipped under MOCK_STOP_BEFORE_INJECT so the Stop
    // fires immediately (see comment above the trust-dialog emission), and
    // under MOCK_EARLY_JSONL — there the delay is re-applied AFTER the early
    // transcript write instead, so the JSONL really lands before the deadline
    // the held-open session must survive.
    if mock_delay_stop_ms > 0 && !mock_stop_before_inject && !mock_early_jsonl {
        thread::sleep(Duration::from_millis(mock_delay_stop_ms));
    }

    // bf-5206: gate Stop on actual prompt receipt. Real Claude Code only fires
    // the Stop hook AFTER it receives and processes a user prompt — it never
    // responds to a prompt that was never sent. mock_claude previously fired Stop
    // on a fixed path regardless of input, so in the stream-json / text mock runs
    // Stop landed before claude-print's startup sequencer reached PROMPT_INJECTED,
    // tripping the EC-7 backstop in session.rs (Stop-before-inject → exit 2 /
    // is_error) on every happy-path run. claude-print delivers the prompt as a
    // bracketed-paste envelope (ESC[200~ … ESC[201~ + CR) written to the PTY
    // master; the slave is in canonical mode, so the trailing CR flushes the whole
    // envelope to stdin in one line and the close marker arrives intact. We block
    // here until we observe ESC[201~, then proceed to fire Stop. Earlier input
    // (the CR that dismisses the trust dialog) is consumed and ignored.
    //
    // Skipped under MOCK_STOP_BEFORE_INJECT (the deliberate EC-7 negative case)
    // and in legacy direct-spawn mode (no claude-print sequencer injects a prompt).
    let injected_prompt = if driven_by_claude_print && !mock_stop_before_inject {
        wait_for_prompt()
    } else {
        String::new()
    };

    // MOCK_ECHO_PROMPT (see its parsing above): the injected prompt IS the
    // answer. Shadowed here — every consumer of the response (the
    // last_assistant_message in the Stop payload, the transcript's assistant
    // text) sits below this point.
    let mock_response = if echo_prompt {
        injected_prompt
    } else {
        mock_response
    };

    // MOCK_IGNORE_TERM_HUP (see its installation above): the prompt wait just
    // ended — for a pool worker only the teardown's master close ends it — so
    // hold the process open rather than firing Stop and exiting, which would
    // spare destroy_worker its grace period and SIGKILL escalation and close
    // the teardown window the knob exists to open.
    if mock_ignore_term_hup {
        loop {
            thread::sleep(Duration::from_secs(3600));
        }
    }

    let Some(fifo_path) = fifo_path else {
        // No FIFO path provided — exit cleanly (used when invoked without args)
        std::process::exit(0);
    };

    // MOCK_UNIQUE_SESSION_ID=1: mint the session id from this process's pid
    // instead of the shared default. Real claude derives a fresh uuid per
    // session; the shared default makes every driven session reuse one
    // transcript PATH, which blurs the sequential-pool-invocation isolation
    // tests (a second caller tailing only its own transcript, never the first
    // caller's file) into indistinguishability.
    let session_id = if env_flag("MOCK_UNIQUE_SESSION_ID") {
        format!("mock-session-pid-{}", std::process::id())
    } else {
        "mock-session-abc123".to_string()
    };
    let cwd = std::env::current_dir()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| "/tmp".to_string());
    // This standalone workspace member cannot call claude_print::util::get_home(),
    // whose docs are the canonical HOME-policy source. Production launches have
    // already validated that HOME exists and is writable; direct fixture launches
    // only mirror the unset/empty rejection here, then surface any filesystem
    // failure while writing. Neither path invents a /root fallback.
    let home = std::env::var_os("HOME")
        .filter(|value| !value.is_empty())
        .map(std::path::PathBuf::from)
        .expect("HOME must be set and non-empty");

    // claudepr-bfe97ce4: model real claude's CLAUDE_CONFIG_DIR handling —
    // with the variable set (claude-print's scrub regressed or bypassed),
    // Claude Code relocates its whole config dir and writes transcripts under
    // `<CLAUDE_CONFIG_DIR>/projects/<slug>/`. Mirroring that faithfully is
    // what lets tests/claude_config_dir_contract.rs prove an inherited
    // redirect never reaches the child: the transcript must land under HOME's
    // real config dir, never under the decoy. pty.rs scrubs the variable, so
    // production-of-record runs (and every other fixture) keep the HOME path.
    let config_root = std::env::var_os("CLAUDE_CONFIG_DIR")
        .filter(|value| !value.is_empty())
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| home.join(".claude"));

    // Compute the cwd slug exactly as claude 2.1.263 does: fold every byte
    // outside [a-zA-Z0-9] to '-', INCLUDING the leading '/' of an absolute
    // path (so non-ASCII alphanumerics fold too, like any other punctuation).
    // Verified live:
    //   /home/coding/claude-print         → -home-coding-claude-print
    //   /tmp/probe-B_no_marker-1788799902 → -tmp-probe-B-no-marker-1788799902
    // mock-claude and claude-print's poller::cwd_to_slug must agree here — the
    // stream-json discovery reader watches the directory claude-print derives,
    // while the mock writes the directory it derives. (bead claudepr-26e7a0b6)
    let cwd_slug: String = cwd
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();

    let last_msg_part = if omit_last_message {
        String::new()
    } else {
        format!(
            ",\"last_assistant_message\":\"{}\"",
            json_escape(&mock_response)
        )
    };

    // transcript_path reported in the Stop payload. Held as a String so the
    // same path is both advertised to claude-print AND written below (the
    // contract real claude honors). None when the caller asked to omit it.
    let transcript_path: Option<String> = if omit_transcript_path {
        None
    } else {
        Some(
            config_root
                .join("projects")
                .join(&cwd_slug)
                .join(format!("{session_id}.jsonl"))
                .to_string_lossy()
                .into_owned(),
        )
    };

    let transcript_path_part = match &transcript_path {
        Some(p) => format!(",\"transcript_path\":\"{}\"", json_escape(p)),
        None => String::new(),
    };

    // claudepr-f3ed858a: each optional field is emitted only when present, so
    // any sparse combination is expressible. With every omit knob set the
    // payload degenerates to {"hook_event_name":"Stop"} — the minimal shape a
    // forward-compatible claude could legally send.
    let session_id_part = if omit_session_id {
        String::new()
    } else {
        format!(",\"session_id\":\"{session_id}\"")
    };
    let cwd_part = if omit_cwd {
        String::new()
    } else {
        format!(",\"cwd\":\"{cwd}\"")
    };
    let unknown_fields_part = if unknown_fields {
        // A scalar and a nested object claude-print has never heard of.
        ",\"future_field\":42,\"nested\":{\"a\":[1,2],\"b\":\"x\"}"
    } else {
        ""
    };

    let payload = format!(
        "{{\"hook_event_name\":\"Stop\"{session_id_part}{transcript_path_part}{cwd_part}{last_msg_part}{unknown_fields_part}}}\n"
    );

    // claudepr-a927ec0c: emulate the UserPromptSubmit hook real claude fires at
    // prompt submission. claude-print installs a relay hook (--settings=) that
    // cats this payload into `session-identity.json` beside stop.fifo, giving
    // the stream-json reader an exact per-drive binding BEFORE any assistant
    // event exists — under same-cwd concurrency the discovery fallback cannot
    // tell this session's transcript from a sibling's, so identity is what the
    // reader binds to. Same omit knobs as the Stop payload above, so every
    // sparse shape is expressible on both; a field omitted here is one the
    // reader must not rely on for binding either. Gated like wait_for_prompt:
    // no prompt was ever submitted in the MOCK_STOP_BEFORE_INJECT case, and
    // legacy direct-spawn mode has no claude-print settings dir to write into.
    // Timed just before the Stop write: the reader must never see transcript
    // content before identity, and the transcript JSONL below lands after Stop
    // (later still with MOCK_DELAY_JSONL), so this ordering preserves that
    // invariant on every scenario. (MOCK_EARLY_JSONL writes the JSONL between
    // this identity write and the Stop write — still after identity.)
    if driven_by_claude_print && !mock_stop_before_inject {
        let identity_payload = format!(
            "{{\"hook_event_name\":\"UserPromptSubmit\"{session_id_part}{transcript_path_part}{cwd_part}}}\n"
        );
        if let Some(settings_path) = &settings_arg {
            if let Some(settings_dir) = std::path::Path::new(settings_path).parent() {
                let identity_file = settings_dir.join("session-identity.json");
                if let Ok(mut file) = std::fs::OpenOptions::new()
                    .write(true)
                    .create(true)
                    .truncate(true)
                    .open(&identity_file)
                {
                    let _ = file.write_all(identity_payload.as_bytes());
                }
            }
        }
    }

    // The derived-transcript fallback path (claudepr-f3ed858a): at the path
    // claude-print must DERIVE from session_id + cwd (the whole point of the
    // derivation fallback: real claude writes the JSONL there even when it
    // omits transcript_path). Requires session_id + cwd advertised; without
    // them there is no filename. Computed before the Stop write so the
    // MOCK_EARLY_JSONL early write below can use it too.
    let derived_transcript_path: Option<String> =
        if transcript_path.is_none() && write_derived_jsonl && !omit_session_id && !omit_cwd {
            Some(
                config_root
                    .join("projects")
                    .join(&cwd_slug)
                    .join(format!("{session_id}.jsonl"))
                    .to_string_lossy()
                    .into_owned(),
            )
        } else {
            None
        };

    // claudepr-33fdf4ed: MOCK_EARLY_JSONL=1 — write the transcript NOW (the
    // prompt has arrived; the session is mid-turn) and hold the Stop payload
    // back for MOCK_DELAY_STOP, so the session stays alive past
    // claude-print's stream-json first-output deadline with transcript
    // events already flowing. The persistence gate mirrors the late write
    // below; the transcript still lands AFTER the identity write, preserving
    // the reader's binding invariant.
    if mock_early_jsonl && !mock_stop_before_inject {
        if let Some(path) = transcript_path.clone().or(derived_transcript_path.clone()) {
            if transcript_saving_disabled() {
                eprintln!(
                    "mock-claude: Transcript saving is off — child-session marker inherited; \
                     not writing {path}"
                );
            } else {
                write_transcript_jsonl(&path, &mock_response, &session_id, mock_is_error);
                // The pre-prompt MOCK_DELAY_STOP was skipped; hold the
                // session open HERE instead — after the transcript exists,
                // before Stop.
                if mock_delay_stop_ms > 0 {
                    thread::sleep(Duration::from_millis(mock_delay_stop_ms));
                }
            }
        }
    }

    // O_WRONLY on a FIFO blocks until a reader opens the other end.
    if let Ok(mut file) = std::fs::OpenOptions::new().write(true).open(&fifo_path) {
        let _ = file.write_all(payload.as_bytes());
    }

    // bf-3isy: write the transcript JSONL to the path advertised above. With
    // MOCK_DELAY_JSONL the write lands <ms> AFTER the Stop payload, so the
    // Stop-before-JSONL race window is real (the retry loop must absorb it).
    // Skipped when transcript_path was omitted — there is no advertised path
    // to honor, and MOCK_OMIT_TRANSCRIPT_PATH's own scenario relies on the
    // last_assistant_message fallback. Skipped under MOCK_EARLY_JSONL too —
    // that knob wrote the file BEFORE the Stop payload above, and a second
    // write here would be a no-op rewrite at best.
    //
    // claudepr-26e7a0b6: the write is ALSO skipped when claude's transcript
    // persistence gate says saving is off (`transcript_saving_disabled`,
    // shared with the early write) — mirroring real claude 2.1.263, which
    // still reports `transcript_path` in the Stop payload but never creates
    // the file when it considers itself a child session. claude-print's
    // pty.rs scrubs both markers and sets the force flag before execvp, so a
    // claude-print-driven mock always writes. A harness that forgets the
    // scrub (or a future claude gating on something new) fails these tests
    // loudly — stream-json emits nothing and json reports zero usage —
    // instead of silently passing.
    if !mock_early_jsonl {
        if let Some(path) = transcript_path.or(derived_transcript_path) {
            if transcript_saving_disabled() {
                eprintln!(
                    "mock-claude: Transcript saving is off — child-session marker inherited; \
                 not writing {path}"
                );
            } else {
                if mock_delay_jsonl_ms > 0 {
                    thread::sleep(Duration::from_millis(mock_delay_jsonl_ms));
                }
                write_transcript_jsonl(&path, &mock_response, &session_id, mock_is_error);

                // MOCK_APPEND_ON_TERM=1 (claudepr-61cb0f95): arm the teardown
                // window. On SIGTERM (pool teardown's group signal) or SIGHUP
                // (what the master close delivers first), append one extra result
                // line to the transcript just written, then _exit — the last
                // thing the worker does before the daemon observes its exit and
                // replies to the release. The stream-json reader of a caller
                // whose release reached the daemon BEFORE the drain signal must
                // therefore forward this line; a caller that drained first joins
                // its reader before the release can trigger the append, and the
                // line never surfaces. That asymmetry is the release-before-drain
                // pin. Arming happens here — after the transcript exists — so
                // only a teardown of a fully-served worker can fire it; the
                // hold-alive at the end of main keeps the worker from exiting on
                // its own, so the client's release (not an early exit) is what
                // triggers the append.
                if env_flag("MOCK_APPEND_ON_TERM") {
                    let file = std::fs::OpenOptions::new()
                        .append(true)
                        .open(&path)
                        .unwrap_or_else(|e| panic!("mock-claude: cannot append-open {path}: {e}"));
                    APPEND_ON_TERM_FD.store(file.into_raw_fd(), Ordering::Relaxed);
                    // SAFETY: signal(2) installs the handlers above; nothing else
                    // runs first. Raw libc rather than nix for the same reason as
                    // the SIGINT trap: the handler needs only signal(2)/write(2).
                    unsafe {
                        libc::signal(
                            libc::SIGTERM,
                            append_on_term_handler as *const () as libc::sighandler_t,
                        );
                        libc::signal(
                            libc::SIGHUP,
                            append_on_term_handler as *const () as libc::sighandler_t,
                        );
                    }
                }
            }
        }
    } // !mock_early_jsonl

    // claudepr-8dcf53ce: degraded-run Stop duplication (MOCK_EXTRA_STOPS, see
    // its parsing above). Each extra firing is its own write-end open + write
    // + close — byte-for-byte how an extra `cat > fifo` hook invocation lands.
    // Extra firing 1 re-sends the real payload unchanged (the measured
    // permission-denied shape: the same turn's Stop fired twice); every firing
    // after that is a spurious phantom turn with a different session_id, a
    // transcript_path this mock NEVER writes, and a distinct
    // last_assistant_message — so a driver that acts on any later payload
    // produces visibly wrong output (wrong session id, fallback text) instead
    // of silently passing. The writes cannot block: claude-print holds the
    // FIFO read-end open for the whole session and each payload is far below
    // the pipe buffer. Whether the driver's single FIFO read sweeps these into
    // the same buffer as the first payload or they land after it has returned
    // and are discarded at cleanup, exactly one clean result must come out.
    for i in 0..mock_extra_stops {
        let extra_payload = if i == 0 {
            payload.clone()
        } else {
            let spurious_session = format!("{session_id}-spurious-{i}");
            let spurious_transcript = config_root
                .join("projects")
                .join(&cwd_slug)
                .join(format!("{spurious_session}.jsonl"))
                .to_string_lossy()
                .into_owned();
            format!(
                "{{\"hook_event_name\":\"Stop\",\"session_id\":\"{spurious_session}\",\"transcript_path\":\"{}\",\"cwd\":\"{cwd}\",\"last_assistant_message\":\"spurious extra Stop firing {i}\"}}\n",
                json_escape(&spurious_transcript),
            )
        };
        if let Ok(mut file) = std::fs::OpenOptions::new().write(true).open(&fifo_path) {
            let _ = file.write_all(extra_payload.as_bytes());
        }
    }

    // MOCK_APPEND_ON_TERM: the teardown signal is the exit path (the handler
    // armed after the transcript write appends the late line and _exits), so
    // hold the worker here instead of exiting after Stop — a worker that died
    // on its own would never run the append, and the release ordering test
    // would have nothing to observe.
    if env_flag("MOCK_APPEND_ON_TERM") {
        loop {
            thread::sleep(Duration::from_secs(3600));
        }
    }

    // Exit 0 if stdin is a controlling TTY (login_tty succeeded), 1 otherwise.
    let has_tty = unsafe { libc::isatty(libc::STDIN_FILENO) } == 1;
    std::process::exit(if has_tty { 0 } else { 1 });
}

/// Raw fd of the MOCK_TRAP_SIGINT_REPORT file, pre-opened on the normal path
/// so the signal handler below only touches async-signal-safe calls (write(2),
/// _exit(2)). -1 = the knob is unset and the handler can never run.
static SIGINT_REPORT_FD: AtomicI32 = AtomicI32::new(-1);

/// SIGINT trap for MOCK_TRAP_SIGINT_REPORT (see the knob's block in main).
///
/// Appends `sigint` to the report file via write(2) on the pre-opened fd, then
/// _exit(130)s — the documented interrupted-exit code — mirroring how a
/// trapping Claude Code surfaces Ctrl-C to its driver.
extern "C" fn sigint_trap_handler(_: libc::c_int) {
    let fd = SIGINT_REPORT_FD.load(Ordering::Relaxed);
    if fd >= 0 {
        let marker = b"sigint\n";
        // SAFETY: write(2) is async-signal-safe; fd was opened before install.
        unsafe {
            libc::write(fd, marker.as_ptr() as *const libc::c_void, marker.len());
        }
    }
    // SAFETY: _exit(2) is async-signal-safe.
    unsafe { libc::_exit(130) };
}

/// Raw fd of the MOCK_TRAP_TERM_REPORT file, pre-opened on the normal path
/// so the signal handler below only touches the async-signal-safe write(2).
/// -1 means the knob is unset and the handler can never run.
static TERM_REPORT_FD: AtomicI32 = AtomicI32::new(-1);

/// SIGTERM trap for MOCK_TRAP_TERM_REPORT (see the knob's block in main).
///
/// Appends `sigterm` to the report file via write(2) and returns. Returning is
/// intentional: it forces the session driver's two-second grace and SIGKILL
/// escalation to do the final cleanup, while the marker proves SIGTERM was
/// delivered to the child first.
extern "C" fn term_trap_handler(_: libc::c_int) {
    let fd = TERM_REPORT_FD.load(Ordering::Relaxed);
    if fd >= 0 {
        let marker = b"sigterm\n";
        // SAFETY: write(2) is async-signal-safe; fd was opened before install.
        unsafe {
            libc::write(fd, marker.as_ptr() as *const libc::c_void, marker.len());
        }
    }
}

/// Raw fd of the MOCK_APPEND_ON_TERM transcript, append-mode, pre-opened on
/// the normal path (see the knob's block after the transcript write) so the
/// handler below only touches async-signal-safe calls. -1 = the knob is unset
/// and the handler can never run.
static APPEND_ON_TERM_FD: AtomicI32 = AtomicI32::new(-1);

/// Teardown trap for MOCK_APPEND_ON_TERM (see the knob's block in main).
///
/// Appends one extra `"type":"result"` event to the transcript via write(2)
/// on the pre-opened append fd, then _exit(0)s — so the line is on disk
/// before the pool daemon observes this worker's exit and answers the
/// client's release. Forwarded by a caller that released before draining;
/// invisible to one that drained first. That discriminator is the release-
/// before-drain pin (tests/serve.rs
/// pool_socket_pooled_release_precedes_the_stream_json_drain).
extern "C" fn append_on_term_handler(_: libc::c_int) {
    let fd = APPEND_ON_TERM_FD.load(Ordering::Relaxed);
    if fd >= 0 {
        let line = b"{\"type\":\"result\",\"session_id\":\"late-teardown-line\"}\n";
        // SAFETY: write(2) is async-signal-safe; fd was opened before install.
        unsafe {
            libc::write(fd, line.as_ptr() as *const libc::c_void, line.len());
        }
    }
    // SAFETY: _exit(2) is async-signal-safe.
    unsafe { libc::_exit(0) };
}

fn env_flag(key: &str) -> bool {
    std::env::var(key).map(|v| v == "1").unwrap_or(false)
}

/// Read a boolean env var with an explicit default for the unset case (bf-5206).
///
/// Unlike [`env_flag`] (false unless the value is exactly `"1"`), this treats an
/// unset variable as `default`, `"0"` as false, and any other value as true.
/// Used for `MOCK_TRUST_DIALOG`, which is ON by default so mock_claude emits the
/// first-run trust prompt like real Claude Code.
fn env_bool_default(key: &str, default: bool) -> bool {
    match std::env::var(key).ok().as_deref() {
        Some("0") => false,
        Some("") => default,
        Some(_) => true,
        None => default,
    }
}

/// Consume the keys that dismiss the trust dialog, applying claude's own
/// selection semantics (claudepr-fe3d3160).
///
/// The caret starts on "No, exit" — the refusing entry, which is what claude
/// 2.1.263 highlights by default. Arrow keys move it and Enter confirms
/// whatever is highlighted. Confirming the refusing entry is precisely the
/// failure that killed every claude-print session in an untrusted cwd, so
/// instead of quietly succeeding the mock exits 3 with a diagnostic on stderr:
/// any driven run that regresses to a bare-CR dismissal fails fast and names
/// the bug. EOF or a read error returns without comment — there is no driver
/// left to talk to, and `wait_for_prompt` reports that state in its own way.
fn dismiss_trust_dialog() {
    use std::io::Read;

    /// Entry index the caret starts on: the refusing default in claude 2.1.263.
    const REFUSING: usize = 0;
    /// Entry index of "Yes, I trust this folder".
    const TRUSTING: usize = 1;

    let stdin = std::io::stdin();
    let mut handle = stdin.lock();
    let mut caret = REFUSING;
    let mut pending: Vec<u8> = Vec::new();
    let mut buf = [0u8; 64];
    loop {
        match handle.read(&mut buf) {
            Ok(0) | Err(_) => return,
            Ok(n) => pending.extend_from_slice(&buf[..n]),
        }
        while !pending.is_empty() {
            if pending.starts_with(b"\x1b[B") {
                // Down.
                pending.drain(..3);
                caret = (caret + 1).min(TRUSTING);
            } else if pending.starts_with(b"\x1b[A") {
                // Up.
                pending.drain(..3);
                caret = caret.saturating_sub(1);
            } else if pending[0] == b'\r' || pending[0] == b'\n' {
                // Enter confirms whatever the caret is on.
                pending.clear();
                if caret == TRUSTING {
                    return;
                }
                eprintln!(
                    "mock-claude: trust dialog confirmed the highlighted REFUSING entry 'No, exit' \
                     (a bare Enter while the caret sits on the refusing default) — the driver must \
                     move the caret to 'Yes, I trust this folder' first (claudepr-fe3d3160)"
                );
                std::process::exit(3);
            } else {
                // Probe responses and any other non-selection bytes.
                pending.remove(0);
            }
        }
    }
}

/// Block until claude-print injects the prompt via bracketed paste (bf-5206),
/// returning the injected prompt text.
///
/// See the call site for why this gating is required. Reads stdin until the
/// bracketed-paste close marker `ESC[201~` is observed, then returns the bytes
/// between the open marker `ESC[200~` and that close marker as lossy UTF-8 —
/// the prompt exactly as claude-print delivered it. The trust-dialog dismissal
/// keys arrive before the envelope, so they never leak into the capture; the
/// trailing `CR` sits outside the close marker, so it never leaks in either.
/// EOF or a read error without a complete envelope returns an empty string
/// (defensive: there is nothing to wait for if stdin is closed or not a TTY).
///
/// The capture is capped: a writer past the cap still unblocks at the close
/// marker, but cannot pin unbounded fixture memory.
fn wait_for_prompt() -> String {
    use std::io::Read;
    // Bracketed-paste markers. The close marker's presence on stdin means
    // claude-print has delivered the prompt; the text between the two is the
    // prompt itself (MOCK_ECHO_PROMPT).
    const PASTE_OPEN: &[u8] = b"\x1b[200~";
    const PASTE_CLOSE: &[u8] = b"\x1b[201~";
    const CAP: usize = 1 << 20;

    let stdin = std::io::stdin();
    let mut handle = stdin.lock();
    let mut buf = [0u8; 256];
    // Everything read so far, capped. Small by construction (one prompt per
    // session), so a full-buffer marker scan per read stays trivial.
    let mut all: Vec<u8> = Vec::with_capacity(PASTE_CLOSE.len() * 4);
    let mut open_at: Option<usize> = None;
    loop {
        match handle.read(&mut buf) {
            Ok(0) | Err(_) => return String::new(), // EOF: envelope never completed.
            Ok(n) => {
                if all.len() < CAP {
                    all.extend_from_slice(&buf[..n]);
                }
                if open_at.is_none() {
                    open_at = all.windows(PASTE_OPEN.len()).position(|w| w == PASTE_OPEN);
                }
                if let Some(open) = open_at {
                    let body_from = open + PASTE_OPEN.len();
                    if let Some(rel) = all[body_from..]
                        .windows(PASTE_CLOSE.len())
                        .position(|w| w == PASTE_CLOSE)
                    {
                        return String::from_utf8_lossy(&all[body_from..body_from + rel])
                            .into_owned();
                    }
                }
            }
        }
    }
}

fn env_u64(key: &str, default: u64) -> u64 {
    std::env::var(key)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

/// The `MOCK_TRUST_FROM_CLAUDE_JSON` trust read: is this process's cwd marked
/// trusted in `$HOME/.claude.json`? Mirrors the read real claude makes — trust
/// comes only from that file (claude-print scrubs `CLAUDE_CONFIG_DIR`, so the
/// child-side path is always `$HOME/.claude.json`), the key is the resolved cwd
/// (the same `getcwd` view both processes share), and the flag must be exactly
/// the boolean `true`. Absence, unparseable content, or any shape mismatch
/// reads as untrusted: the dialog is the fallback — the same
/// scanner-remains-the-fallback stance claude-print's own pretrust takes.
fn cwd_pretrusted_in_claude_json() -> bool {
    let Some(home) = std::env::var_os("HOME")
        .filter(|value| !value.is_empty())
        .map(std::path::PathBuf::from)
    else {
        return false;
    };
    let Ok(cwd) = std::env::current_dir() else {
        return false;
    };
    let Ok(content) = std::fs::read_to_string(home.join(".claude.json")) else {
        return false;
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&content) else {
        return false;
    };
    value
        .get("projects")
        .and_then(|projects| projects.get(cwd.to_string_lossy().as_ref()))
        .and_then(|entry| entry.get("hasTrustDialogAccepted"))
        .and_then(|flag| flag.as_bool())
        == Some(true)
}

/// Escape a string for safe embedding inside a JSON string literal.
///
/// Handles the characters that matter for MOCK_RESPONSE values: backslash,
/// double-quote, and the JSONL-breaking control chars (newline / CR / tab — a
/// raw newline would split one logical event across two lines and break
/// `transcript::parse_transcript`'s line-based reader).
fn json_escape(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\t', "\\t")
}

/// claude's transcript persistence gate (claudepr-26e7a0b6, verified in the
/// claude 2.1.263 bundle): `CLAUDE_CODE_FORCE_SESSION_PERSISTENCE` set →
/// always save; else `CLAUDE_CODE_CHILD_SESSION` or
/// `CLAUDE_CODE_SKIP_PROMPT_HISTORY` set → "Transcript saving is off", no
/// transcript file. Shared by the Stop-time write and the MOCK_EARLY_JSONL
/// early write (claudepr-33fdf4ed) so both honor the same gate. Real claude
/// still reports `transcript_path` while gated off; claude-print's pty.rs
/// scrubs the markers and sets the force flag before execvp, so a
/// claude-print-driven mock always writes — a harness that forgets the scrub
/// fails tests loudly instead of silently passing.
fn transcript_saving_disabled() -> bool {
    let force_persistence =
        std::env::var_os("CLAUDE_CODE_FORCE_SESSION_PERSISTENCE").is_some_and(|v| !v.is_empty());
    !force_persistence
        && (std::env::var_os("CLAUDE_CODE_CHILD_SESSION").is_some()
            || std::env::var_os("CLAUDE_CODE_SKIP_PROMPT_HISTORY").is_some())
}

/// Write a well-formed Claude Code transcript JSONL file at `path`.
///
/// Emits two lines — an `assistant` event (the turn text + a usage object
/// carrying all four token fields) followed by a `result` event — which is the
/// minimal shape `transcript::parse_transcript` needs to extract text, usage,
/// session_id, and is_error. Parent directories are created as needed. Errors
/// are swallowed: mock_claude is a test fixture, and a failed write simply
/// leaves the retry loop / last_assistant_message fallback as the source of
/// truth (matching pre-bf-3isy behavior).
fn write_transcript_jsonl(path: &str, response: &str, session_id: &str, is_error: bool) {
    if let Some(parent) = std::path::Path::new(path).parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    // assistant event — message.id, content text=MOCK_RESPONSE, all 4 usage
    // token fields (non-zero so the happy-path "non-zero token counts"
    // assertion holds).
    let assistant = format!(
        "{{\"type\":\"assistant\",\"message\":{{\"id\":\"msg_mock_001\",\"content\":[{{\"type\":\"text\",\"text\":\"{text}\"}}],\"usage\":{{\"input_tokens\":10,\"output_tokens\":25,\"cache_creation_input_tokens\":5,\"cache_read_input_tokens\":15}}}}}}",
        text = json_escape(response)
    );
    // result event — is_error reflects MOCK_IS_ERROR; session_id flows through
    // to the SessionResult so callers can assert on it.
    let result = format!(
        "{{\"type\":\"result\",\"session_id\":\"{session_id}\",\"is_error\":{is_error}}}",
        is_error = if is_error { "true" } else { "false" }
    );

    let _ = std::fs::write(path, format!("{assistant}\n{result}\n"));
}
