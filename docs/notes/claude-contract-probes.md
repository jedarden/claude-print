# Claude Code Runtime Contract Probes — measured behavior

**Measured against:** `claude` 2.1.358 (`2.1.358 (Claude Code)`), 2026-12-25, on the
claude-print dev host. Probe harness: `scripts/probe-claude-contracts.sh` (merge /
suppression / single-turn Stop), `scripts/probe-stop-toolallowed.sh` (multi-round
Stop contract, print mode), `scripts/probe-tui-second-turn.sh` (TUI
once-per-turn contract), and `scripts/probe-stop-edge-contracts.sh` (the edge
measurements — sleeping-hook cross-source concurrency and degraded-path
permission-denied Stop counts, added 2026-09-25; relay-hook timeout
enforcement, added 2026-09-26).
Re-run them after any Claude Code update; results are
version-pinned — the maintenance workflow (drift detection, re-run procedure,
re-pin checklist, follow-up rule) is defined in §Maintenance at the bottom of
this file and made executable by `scripts/contract-maintenance-gate.sh`
(detection step: `scripts/check-claude-version-bump.sh`), which CI runs on
every push as a mandatory gate — drift fails the build until the re-pin lands
(see §Maintenance → Wiring).
Resolves plan PO-1, PO-2, OQ-1, OQ-2 and the Stop-poller
assumption (plan §7 Stop Poller and the glossary Stop-hook note).

**Re-measurement history.** First measured against 2.1.270 on 2026-09-13
(claudepr-6ef2541c). On 2026-09-24 (claudepr-3094ab2e — the re-pin that also
made drift a mandatory CI gate) the suite ran **twice**: fully against
2.1.281, then the host auto-updated to 2.1.282 mid-re-pin and the whole
suite was re-run against 2.1.282 the same evening — two consecutive versions,
identical contracts, and a live demonstration of the drift cadence the gate
exists for. The runs: merge (P2/P6), suppression (P3), `=none` rejection
(P5) and the once-per-source single-turn Stop all reproduced exactly on both;
the `--max-turns` cutoff again fired no Stop (T3, exit 1); the permitted-tool
arms re-measured the multi-round and TUI Stop contracts
(`probe-stop-toolallowed.sh`, `probe-tui-second-turn.sh` — outcomes recorded
in §Stop firing contract below). Evidence tables below cite the 2.1.358
re-measurement — the same version the **Measured against:** stamp and the
active fixtures pin — so the doc body upholds the one-pin invariant the gate
enforces on the fixtures. Since claudepr-893bfc4e (2026-09-30) that upholding
is mechanical, not by-hand: the detection step parses the stamp, every
evidence-table row, and every `Evidence (…)` preamble out of this markdown
and fails (exit 2) on any cited version that is neither the active pin nor
explicitly marked historical on the same line — so the fixtures-move/
prose-lags shape of an incomplete re-pin (the reverted claudepr-2e8c3884)
fails CI instead of surviving to review. The two 2.1.270 measurements the
2.1.281/2.1.282 re-pins had left unrepeated — the sleeping-hook
concurrency probe and the
degraded-path extra Stop — were re-measured against that same pinned 2.1.282
on 2026-09-25 (claudepr-d9553d38, `scripts/probe-stop-edge-contracts.sh`,
which is now part of the probe set): concurrent cross-source execution
reproduced in **12/12** event pairs and the extra-Stop hazard **did not
reproduce** (15/15 permission-denied runs across three invocations fired
exactly one Stop). The relay-hook timeout-enforcement contract (Arm T of the
same script, added 2026-09-26, claudepr-352cf1df) was likewise measured
against that same pinned 2.1.282 — §Hook-timeout enforcement below — so every
contract this document states is backed by a measurement of the pinned
version. The move to 2.1.289 (claudepr-9e054b3d, 2026-10-04) re-ran the full
four-probe set under the version guard against the pinned
`~/.local/share/claude/versions/2.1.289` binary. Merge, source suppression,
Stop counts, the max-turns cutoff, cross-source concurrency, degraded-path
counts, and hook-timeout enforcement matched the prior pin. A sandboxed,
authenticated claude-print stream-json PTY capture in the same pinned session
produced 40 records; stdout was byte-identical to the transcript, with no
`result`, CR, or blank lines. Its assistant tool-use record carried
`wireToolInputs`. The prior 2.1.288 measurement is retained as historical
fixture evidence, as are the 2.1.287 and earlier captures. The
only
2.1.270 numbers still quoted below — the superseded TUI timings kept for
per-version contrast — carry an explicit historical attribution where they
appear; inside the evidence tables that attribution is the word `historical`
on the same line as the superseded number, which is exactly what the
detection step's prose check accepts for a non-pin citation. Per-version
fixtures:
`tests/fixtures/claude_contracts_v2.1.281.json`,
`tests/fixtures/claude_contracts_v2.1.282.json`,
`tests/fixtures/claude_contracts_v2.1.283.json`,
`tests/fixtures/claude_contracts_v2.1.284.json`,
historical `tests/fixtures/claude_contracts_v2.1.285.json`,
`tests/fixtures/claude_contracts_v2.1.286.json`,
`tests/fixtures/claude_contracts_v2.1.287.json`, and
`tests/fixtures/claude_contracts_v2.1.288.json` (prior same-host runs,
retained), `tests/fixtures/claude_contracts_v2.1.289.json` (retained),
`tests/fixtures/claude_contracts_v2.1.290.json` (the prior pin), and
`tests/fixtures/claude_contracts_v2.1.292.json` (the prior pin) and
`tests/fixtures/claude_contracts_v2.1.294.json` (the prior pin), and
`tests/fixtures/claude_contracts_v2.1.296.json` (retained) and
historical `tests/fixtures/claude_contracts_v2.1.299.json` and
`tests/fixtures/claude_contracts_v2.1.300.json` and
`tests/fixtures/claude_contracts_v2.1.301.json` (retained) and
historical `tests/fixtures/claude_contracts_v2.1.302.json` and
`tests/fixtures/claude_contracts_v2.1.303.json` (prior pins; the 2.1.303 pin
was measured 2026-10-19 by claudepr-9bdddad9 and landed 2026-10-22 as history
when claudepr-f664c5cd re-pinned past it),
and `tests/fixtures/claude_contracts_v2.1.307.json` and
`tests/fixtures/claude_contracts_v2.1.309.json` (prior pins; the 2.1.309 pin
was measured 2026-10-24 by claudepr-ab96e84a and landed as history when
claudepr-5bd6732c re-pinned past it; the 2.1.308 measurement of 2026-10-23
never landed a pin — the host auto-updated again before its re-pin commit,
and the split children of claudepr-2f73a845 re-measured on 2.1.309) and
`tests/fixtures/claude_contracts_v2.1.311.json` (a prior pin) and
`tests/fixtures/claude_contracts_v2.1.312.json` (the prior pin, measured
2026-10-28 by claudepr-069683c7, landed as history when claudepr-4123b744
re-pinned past it) and
`tests/fixtures/claude_contracts_v2.1.314.json` (the prior pin, measured
2026-10-30 by claudepr-4123b744, landed as history when claudepr-a628ef36
re-pinned past it) and
`tests/fixtures/claude_contracts_v2.1.316.json` (the prior pin, measured
2026-11-01 by claudepr-a628ef36, landed as history when claudepr-cd744f39
re-pinned past it) and
`tests/fixtures/claude_contracts_v2.1.317.json` (the prior pin, measured
2026-11-03 by claudepr-cd744f39, landed as history when claudepr-6d273894
re-pinned past it) and
`tests/fixtures/claude_contracts_v2.1.318.json` (the prior pin, measured
2026-11-04 by claudepr-6d273894, landed as history in this re-pin) and
`tests/fixtures/claude_contracts_v2.1.319.json` (the prior pin, measured
2026-11-06 by claudepr-66b09fde, landed as history in this re-pin),
`tests/fixtures/claude_contracts_v2.1.321.json` (measured 2026-11-10 by
claudepr-62b4de20, retained as history), and
`tests/fixtures/claude_contracts_v2.1.322.json` (measured 2026-11-11 by
claudepr-43ffc2a9, retained as history), and
`tests/fixtures/claude_contracts_v2.1.323.json` (the prior pin, measured
2026-11-13 by claudepr-cda1493c, landed as history in this re-pin), and
`tests/fixtures/claude_contracts_v2.1.325.json` (the prior pin, measured
2026-11-14 by claudepr-9b168e53, landed as history in this re-pin), and
`tests/fixtures/claude_contracts_v2.1.326.json` (the prior pin, measured
2026-11-17 by claudepr-cc906f52, landed as history in this re-pin), and
`tests/fixtures/claude_contracts_v2.1.327.json` (the prior pin, measured
2026-11-18 by claudepr-8d4eb55f, landed as history in this re-pin), and
`tests/fixtures/claude_contracts_v2.1.331.json` (the prior pin, measured
2026-11-24 by claudepr-f0321ea0, landed as history in this re-pin), and
`tests/fixtures/claude_contracts_v2.1.332.json` (the prior pin, measured
2026-11-25 by claudepr-71048ad2, landed as history in this re-pin), and
`tests/fixtures/claude_contracts_v2.1.333.json` (the prior pin, measured
2026-12-01 by claudepr-014e1af6, landed as history in this re-pin), and
`tests/fixtures/claude_contracts_v2.1.335.json` (a prior pin, measured
2026-12-03 by claudepr-a28dd9c5), and
`tests/fixtures/claude_contracts_v2.1.336.json` (a prior pin, measured
2026-12-04 by claudepr-42591332, landed as history in this re-pin), and
`tests/fixtures/claude_contracts_v2.1.337.json` (a prior pin, measured
2026-12-05 by claudepr-335d2f43, landed as history in this re-pin), and
`tests/fixtures/claude_contracts_v2.1.340.json` (historical prior pin, measured
2026-12-09 by claudepr-ff133d72, landed as history in this re-pin), and
`tests/fixtures/claude_contracts_v2.1.341.json` (historical prior pin, measured
2026-12-10 by claudepr-2f2073ad), and
`tests/fixtures/claude_contracts_v2.1.345.json` (historical prior pin, measured
2026-12-11 by claudepr-c93c0909, landed as history in this re-pin), and
`tests/fixtures/claude_contracts_v2.1.346.json` (historical prior pin, measured
2026-12-12 by claudepr-aac5f728), and
`tests/fixtures/claude_contracts_v2.1.347.json` (historical prior pin, measured
2026-12-15 by claudepr-9cc40047), and
`tests/fixtures/claude_contracts_v2.1.348.json` (historical prior pin, measured
2026-12-15 by claudepr-760fe42c),
`tests/fixtures/claude_contracts_v2.1.349.json` (historical prior pin, measured
2026-12-16 by claudepr-5a50527f),
`tests/fixtures/claude_contracts_v2.1.350.json` (historical prior pin, measured
2026-12-16 by claudepr-1e2725b6), and
`tests/fixtures/claude_contracts_v2.1.352.json` (historical prior pin, measured
2026-12-17 by claudepr-fc64e305), and
`tests/fixtures/claude_contracts_v2.1.353.json` (historical prior pin, measured
2026-12-18 by claudepr-c74aafcd), and
`tests/fixtures/claude_contracts_v2.1.354.json` (historical prior pin, measured
2026-12-21 by claudepr-e9db9e79), and
`tests/fixtures/claude_contracts_v2.1.355.json` (historical prior pin, measured
2026-12-22 by claudepr-8d178217), and
`tests/fixtures/claude_contracts_v2.1.356.json` (historical prior pin, measured
2026-12-22 by claudepr-5d5e2437), and
`tests/fixtures/claude_contracts_v2.1.357.json` (historical prior pin, measured
2026-12-23 by claudepr-d4e65167), and
`tests/fixtures/claude_contracts_v2.1.358.json` (the active pin, measured
2026-12-25 by claudepr-984ed2d5).

That incident also exposed a design gap that outlived it: the straddle was
recoverable only because it was *noticed* — an unnoticed one would have
pinned mixed-version evidence that neither the gate nor the one-pin invariant
can detect after the fact. Since 2026-09-26 (claudepr-9fe76ef4) the probes
are guarded against straddling at all: each run pins the binary it resolved
at start and aborts as failed unless that binary's version holds to the end
of the run (§Version guard below).

The maintenance gate covers both active version-pinned fixture families:
`tests/fixtures/claude_contracts_v*.json` (the active reference is the
fixture selected by `tests/claude_contracts.rs`) and
`tests/fixtures/stream_json_golden_v*` (the active
`.{input,expected,errors}.jsonl` triple selected by
`tests/stream_json_contract.rs`). Historical captures may remain beside the
active files, but every active reference must be re-measured and re-pinned
with the same Claude version — and since claudepr-b590e46d (2026-09-25) the
active pins must agree with each other and with the **Measured against:**
stamp as one measurement of one version; the detector rejects divergence
outright (exit 2, no claude consulted), and the always-on
`active_fixture_families_share_one_pinned_version` test in
`tests/contract_maintenance.rs` enforces the same invariant in every
`cargo test` run while explicitly exempting unreferenced historical files.
The stream-json golden family — born pinned to 2.1.270 while the runtime pin
had moved to 2.1.282, leaving the gate intentionally red (claudepr-e65ab413)
— was re-measured and re-pinned to 2.1.282 on 2026-09-25: two sandboxed PTY
sessions through claude-print itself re-verified the PTY transcript shape
(no `result` record; compact JSON; no CR/blank lines), the 2.1.282
user/assistant/`mode` record envelopes (the assistant envelope now carries
`session_id` *and* `sessionId`, `model`, `stop_reason`, and an expanded
`usage`; 2.1.282 also writes `mode`, `permission-mode`, `attachment`,
`last-prompt`, `ai-title`, `cost-state` records — all forwarded, the reader
is type-agnostic), and — observed live for the first time on 2.1.282 —
`thinking` blocks (`type`/`thinking`/`signature`) and split assistant
records sharing a `message.id` with distinct `uuid`s. The regenerated
`stream_json_golden_v2.1.282` triple was produced through the capture path
(expected = a replay of the staged input by the real reader thread, errors =
the real `emit_error`), never hand-edited; the `v2.1.270` family is retained
beside it as measurement history. On 2026-10-02 (claudepr-cb9dcf25), one
authenticated sandboxed PTY session through claude-print itself re-verified
the PTY transcript shape against 2.1.288: stdout contained 34 records, no
`result` record, compact JSON, no CR/blank lines, and the production
stream-json replay came out **byte-identical** to the transcript file. The
capture carried the newer `atis-latch`, `file-history-snapshot`, and
attachment records; the reader stayed type-agnostic. The regenerated
`stream_json_golden_v2.1.288` triple came out of the same capture path; the
`v2.1.288` and `v2.1.282` families are retained as history. On 2026-10-04
(claudepr-9e054b3d), a same-session 2.1.289 capture completed with 40 records
and remained byte-identical through the production stream-json replay. Its
assistant tool-use envelope carried `wireToolInputs`; no `thinking` block
occurred in this capture, so the golden keeps that block only as a retained
type-agnostic forwarding case from earlier live captures. The regenerated
`stream_json_golden_v2.1.289` family was derived from the sanitized captured
records, then replayed through the real reader and `emit_error` path.

On 2026-10-06 (claudepr-c02f9cfc), all four guarded probes ran against the
concrete 2.1.290 binary. Merge, source suppression, single-turn and
multi-round Stop counts, the TUI second-turn Stop, the `--max-turns` cutoff,
cross-source concurrency, the denied-tool Stop count, and hook-timeout
enforcement matched the prior active evidence. Arm D now installs a
command-specific Bash deny rule and verifies an errored Bash tool result in
each transcript; 2.1.290 otherwise permitted the unlisted probe command, so
the old implicit-denial setup did not establish the degraded path. The new
Arm S sample was concurrent in 12/12 event pairs, with relay-first in 3/12;
Arm D completed 5/5 denied runs with one Stop each; Arm T killed all 8
overrun firings and all 4 sessions completed at the 5 s timeout. A same-session
sandboxed claude-print stream-json capture contained 40 records, had no
`result`, CR, or blank records, and replayed byte-identically to the
transcript. Its tool-use record carried `wireToolInputs`; the regenerated
2.1.290 golden family was sanitized from that capture and replayed through the
real reader and `emit_error` path.

On 2026-10-07 (claudepr-1558810f), all four guarded probes ran against the
concrete 2.1.292 binary. Merge, source suppression, single-turn and
multi-round Stop counts, the TUI second-turn Stop, the `--max-turns` cutoff,
cross-source concurrency, the denied-tool Stop count, and hook-timeout
enforcement matched the prior active evidence. Arm S was concurrent in 12/12
event pairs, with relay-first in 5/12; Arm D completed 5/5 denied runs with
one Stop each; Arm T killed all 8 overrun firings and all 4 sessions completed
at the 5 s timeout. A same-session sandboxed claude-print stream-json capture
contained 39 records, had no `result`, CR, or blank records, and replayed
byte-identically to the transcript. Its assistant tool-use record carried
`wireToolInputs`; the regenerated 2.1.292 golden family was sanitized from
that capture and replayed through the real reader and `emit_error` path.

On 2026-10-08 (claudepr-49259380), all four guarded probes ran against the
concrete 2.1.294 binary. Merge, source suppression, single-turn and
multi-round Stop counts, the TUI second-turn Stop, the `--max-turns` cutoff,
cross-source concurrency, denied-path counts, and hook-timeout enforcement
matched the prior pin. Arm S was concurrent in 12/12 event pairs, with
relay-first in 5/12; Arm D completed 5/5 denied runs with one Stop each; Arm T
killed all 8 overrun firings while all 4 sessions completed at the 5 s
timeout. The dedicated TUI probe observed one Stop per turn at 1.5 s / 1.5 s.
A same-session authenticated claude-print stream-json capture contained 41
records, had no `result`, CR, or blank records, and replayed byte-identically
to the transcript. Its tool-use record carried `wireToolInputs`, and its
tool-result record carried `permissionDecision`; the sanitized 2.1.294 golden
family was replayed through the real reader and `emit_error` path.

On 2026-10-09 (claudepr-0548e0e4), all four guarded probes ran against the
concrete 2.1.296 binary and each ended `version-guard: verdict=single-version
start=2.1.296 end=2.1.296`. Merge, source suppression, single-turn and
multi-round Stop counts, the TUI second-turn Stop, the `--max-turns` cutoff,
cross-source concurrency, denied-path counts, and hook-timeout enforcement
matched the prior pin. Arm S was concurrent in 12/12 event pairs, with
relay-first in 4/12; Arm D completed 5/5 denied runs with one Stop each; Arm T
killed all 8 overrun firings while all 4 sessions completed with replies.
The timeout-to-exit interval averaged 5.2 s across a 5.0–5.3 s range. The
dedicated TUI probe observed one Stop per turn at 1.5 s / 1.2 s. Arm P was
rerun with `--dangerously-skip-permissions` after the allowed-tools-only
attempt was blocked by the auto-mode classifier; the rerun completed both
sequential Bash rounds and fired one Stop. A same-session authenticated
claude-print stream-json capture contained 41 records, had no `result`, CR,
or blank records, and stdout was byte-identical to the transcript. Its
assistant tool-use record carried `wireToolInputs`, its tool-result record
carried `permissionDecision`, and a thinking block appeared. The new sanitized
2.1.296 golden family was generated from representative records in that
capture, replayed through the real reader, and paired with error bytes from
the real `emit_error` path.

On 2026-10-15 (claudepr-05a74d6c), all four guarded probes ran against the
concrete 2.1.300 binary and ended `version-guard: verdict=single-version
start=2.1.300 end=2.1.300` (historical). Merge, source suppression, one Stop
per completed turn, the `--max-turns` cutoff, cross-source concurrency,
denied-path Stop counts, and hook-timeout enforcement matched the prior pin.
On 2026-10-16 (claudepr-7b323468), all four guarded probes ran against the
concrete 2.1.301 binary and ended `version-guard: verdict=single-version
start=2.1.301 end=2.1.301` (historical). Every contract matched the prior
pin again. Arm S was concurrent in 12/12 event pairs, with relay-first in
3/12; Arm D completed 5/5 denied runs with one Stop each and an errored Bash
result; Arm T killed all 8 overrun firings while all 4 sessions completed
with replies at 5.1 s after Stop-hook start. The dedicated TUI probe observed
one Stop per turn at 13.2 s / 12.6 s, and probe-claude-contracts T2 turn 1
(multi-round tool use, two loaded sources) fired two Stops — one per loaded
source. The allowed-tool TUI arm of probe-stop-toolallowed did not complete
its turns inside the driver window this time (205.1 s each, zero firings, no
rendered reply — an incomplete-turn re-run shape, not a
rendered-reply-without-Stop finding; its Arm P print-mode contract passed:
one Stop, DONE, exit 0). A same-session authenticated claude-print
stream-json capture contained 30 records, had no `result`, CR, or blank
records, and stdout was byte-identical to the transcript. The `date` and
`remote_session_change` attachment types and a `turn_duration` record were
forwarded; the sampled assistant record carried `requestRef`, and no
tool-use or thinking record appeared in this capture.
On 2026-10-17 (claudepr-fa11b4f7), all four guarded probes ran against the
concrete 2.1.302 binary and ended `version-guard: verdict=single-version
start=2.1.302 end=2.1.302` (historical). Every contract matched the prior pin
again. Arm S
was concurrent in 12/12 event pairs, with relay-first in 6/12; Arm D
completed 5/5 denied runs with one Stop each and an errored Bash result; Arm
T killed all 8 overrun firings while all 4 sessions completed with replies at
5.1 s after Stop-hook start. The dedicated TUI probe observed one Stop per
turn at 4.6 s / 3.6 s, and probe-claude-contracts T2 turn 1 (multi-round tool
use, two loaded sources) fired two Stops — one per loaded source. The
allowed-tool TUI arm of probe-stop-toolallowed completed both turns this time
(34.0 s multi-round, 27.0 s plain reply, one Stop each) rather than timing
out as it did on the prior pin; its Arm P print-mode contract passed: one
Stop, DONE, exit 0. A same-session authenticated claude-print stream-json
capture contained 39 records, had no `result`, CR, or blank records, and
stdout was byte-identical to the transcript. The `date` and
`remote_session_change` attachment types and a `turn_duration` record were
forwarded again; the sampled assistant record carried `requestRef`, and no
tool-use or thinking record appeared in this capture. The new sanitized
2.1.302 golden family uses
representatives from this capture and retains the older thinking/split case
with `wireToolInputs`.
Its expected bytes and error objects were checked through the production
reader and emitter.
On 2026-10-19 (claudepr-9bdddad9), all four guarded probes ran against the
concrete 2.1.303 binary and ended `version-guard: verdict=single-version
start=2.1.303 end=2.1.303` (historical). Every contract matched the prior pin
again. Arm S
was concurrent in 12/12 event pairs, with relay-first in 5/12; Arm D
completed 5/5 denied runs with one Stop each and an errored Bash result; Arm
T killed all 8 overrun firings while all 4 sessions completed with replies at
5.1 s after Stop-hook start. The dedicated TUI probe observed one Stop per
turn at 4.8 s / 6.0 s, and probe-claude-contracts T2 turn 1 (multi-round tool
use, two loaded sources) fired two Stops — one per loaded source; its turn 2
did not complete inside the driver window (270.2 s, zero firings — the
incomplete-turn re-run shape, not a rendered-reply-without-Stop finding).
The allowed-tool TUI arm of probe-stop-toolallowed likewise produced zero
firings inside its driver window (as on the 2.1.301 pin, unlike 2.1.302,
which completed both turns); a re-run reproduced the shape, and its Arm P
print-mode contract passed twice: one Stop, DONE, exit 0 both times. The
per-turn TUI evidence for this pin is the dedicated probe.
probe-claude-contracts T1 (multi-round, print mode, exit 0) fired exactly one
own Stop (the probe's per-arm print is the shared log's cumulative project
count, 4, of which P1/P2/P6 own one each), and the T3 cutoff exited 1 with
zero own firings. A same-session authenticated claude-print stream-json
capture contained 29 records, had no `result`, CR, or blank records, and
stdout was byte-identical to the transcript. The `date` and
`remote_session_change` attachment types and `turn_duration` and
`stop_hook_summary` system records were forwarded again; an `auto_mode`
attachment was newly observed; the sampled assistant record carried
`requestRef`, and no tool-use or thinking record appeared in this capture —
and no `ai-title` record either, so the ai-title case is retained from the
2.1.302 live evidence as a historical forwarding case. The new sanitized
2.1.303 golden family uses representatives from this capture, retains that
ai-title case and the older thinking/split case with `wireToolInputs`, and
keeps the blank/spaced-JSON/CRLF framing cases.
Its expected bytes and error objects were produced through the production
reader and emitter.
On 2026-10-22 (claudepr-f664c5cd — the pin that also landed the 2.1.303
measurement above as history, its own re-pin having been superseded before it
committed), all four guarded probes ran against the
concrete 2.1.307 binary and ended `version-guard: verdict=single-version
start=2.1.307 end=2.1.307`. Every contract matched the prior pin again. Arm S
was concurrent in 12/12 event pairs, with relay-first in 3/12. Arm D needed
three invocations: 10 of 15 denied-scenario runs verified an errored Bash
result, every completed run fired exactly one Stop, and the five unverified
runs were model-declined attempts ("no Bash tool is available in this
session" — consistent with the `deferred_tools_delta` attachment this version
newly emits); the shape costs the probe scenario coverage, not a Stop-count
claim. Arm T killed all 8 overrun firings while all 4 sessions completed with
replies at 5.1–5.2 s after Stop-hook start. The dedicated TUI probe observed
one Stop per turn at 9.4 s / 2.8 s, and probe-claude-contracts T2 turn 1
(multi-round tool use, two loaded sources) fired two Stops — one per loaded
source; its turn 2 did not complete inside the driver window (zero firings —
the incomplete-turn re-run shape, not a rendered-reply-without-Stop finding).
The allowed-tool TUI arm of probe-stop-toolallowed likewise produced zero
firings inside its driver window; its Arm P print-mode contract passed: one
Stop, DONE, exit 0. The per-turn TUI evidence for this pin is the dedicated
probe. probe-claude-contracts T1 (multi-round, print mode, exit 0) fired
exactly one own Stop, and the T3 cutoff exited 1 with zero own firings. A
same-session authenticated claude-print stream-json capture contained 32
records, had no `result`, CR, or blank records, and stdout was
byte-identical to the transcript. A `deferred_tools_delta` attachment was
newly observed, and `ai-title` records occurred live again (twice, as on
2.1.302; the 2.1.303 capture had none); `auto_mode`, `date`, and
`remote_session_change` attachments and `turn_duration` and
`stop_hook_summary` system records were forwarded again; the sampled
assistant record carried `requestRef`, and no tool-use or thinking record
appeared in this capture. The new sanitized
2.1.307 golden family uses representatives from this capture, retains the
older thinking/split case with `wireToolInputs`, and
keeps the blank/spaced-JSON/CRLF framing cases.
Its expected bytes and error objects were produced through the production
reader and emitter.
On 2026-10-24 (claudepr-ab96e84a, the re-pin child of claudepr-2f73a845's
auto-split), all four guarded probes ran against the concrete 2.1.309 binary
and ended `version-guard: verdict=single-version start=2.1.309 end=2.1.309`.
Every contract matched the prior pin again. Arm S was concurrent in 24/24
event pairs across two invocations, with relay-first in 6/24 (5/12 then
1/12). Arm D needed two invocations: 5 of 10 denied-scenario runs verified an
errored Bash result, every completed run fired exactly one Stop, and the five
unverified runs were model-declined attempts ("Bash tool isn't available in
this session" — the same declined-attempt shape as the prior pin); the shape
costs the probe scenario coverage, not a Stop-count claim. Arm T killed all
16 overrun firings (8 per invocation) while all 8 sessions completed with
replies at 5.1 s after Stop-hook start. The dedicated TUI probe observed one
Stop per turn at 3.6 s / 10.3 s, and probe-claude-contracts T2 (multi-round
tool use, two loaded sources) completed both its turns inside the driver
window, firing two Stops per turn — one per loaded source. The allowed-tool
TUI arm of probe-stop-toolallowed completed both its prompts at one Stop each
(52.5 s / 27.0 s, both replies rendered; the first reply was a model-declined
attempt — a coverage note, not a Stop-count deviation); its Arm P print-mode
contract passed: one Stop, DONE, exit 0. probe-claude-contracts T1
(multi-round, print mode, exit 0) fired exactly one own Stop, and the T3
cutoff exited 1 with zero own firings. A same-session authenticated
claude-print stream-json capture contained 34 records, had no `result`, CR,
or blank records, and stdout was byte-identical to the transcript. The
envelope set kept the standing attachments (`ai-title` twice again;
`deferred_tools_delta` standing) and newly observed a live
`assistant:thinking` record (the 2.1.307 capture had none), the
`api-request-shape`/`api-request-blob`/`api-request` request-observability
trio, `attachment:prompt_snapshot` carrying tool schema objects (formerly
bare tool names), `agent_listing_delta` with `builtInPluginTypes`,
`auto_mode` with `finishExposedWork`, and `skill_listing` with `digests`;
`session_context.context` arrived empty (the capture cwd was not a git repo,
so a `gitStatus` key-move is indistinguishable from a cwd-conditional
omission); no tool-use record appeared. The new sanitized
2.1.309 golden family uses representatives from this capture (a live thinking
record as the representative), retains the
older thinking/split case with `wireToolInputs`, and
keeps the blank/spaced-JSON/CRLF framing cases.
Its expected bytes and error objects were produced through the production
reader and emitter. The 2.1.308 measurement of 2026-10-23 (same parent bead,
probes against the then-pinned 2.1.308 binary) had found the identical
contracts — concurrent 24/24 with relay-first 4/24, Arm D 8 of 10 verified,
Arm T 16/16 at 5.1 s, TUI 10.1 s / 6.7 s — but its re-pin commit never
landed: the host auto-updated to 2.1.309 first, and this 2.1.309
re-measurement supersedes it.

On 2026-10-28 (claudepr-069683c7, the scheduled drift-watch bead), all four
guarded probes ran against the concrete 2.1.312 binary and ended
`version-guard: verdict=single-version start=2.1.312 end=2.1.312`. Every
contract matched the prior pin again. Arm S was concurrent in 24/24 event
pairs across two invocations, with relay-first in 12/24 (6/12 in each). Arm
D needed two invocations: 6 of 10 denied-scenario runs verified an errored
Bash result, every run — verified or not — exited 0 and fired exactly one
Stop, and the four unverified runs were model-declined attempts ("Bash tool
isn't available in this session" — the same declined-attempt shape as the
prior pin); the shape costs the probe scenario coverage, not a Stop-count
claim. Arm T killed all 16 overrun firings (8 per invocation) while all 8
sessions completed with replies at 5.1 s after Stop-hook start. The
dedicated TUI probe observed one Stop per turn at 7.8 s / 2.1 s, and
probe-claude-contracts T2 (multi-round tool use, two loaded sources)
completed both turns with two Stops per turn — one per loaded source
(49.0 s / 32.5 s). The allowed-tool TUI arm of probe-stop-toolallowed hit a
zero-firing driver window (both prompts, 205.1 s, zero firings — the
incomplete-turn window shape of 2.1.307 and 2.1.308, historical; not a
rendered-reply-without-Stop finding); its Arm P print-mode contract passed:
one Stop, DONE, exit 0. probe-claude-contracts T1 (multi-round, print mode,
exit 0) fired exactly one own Stop, and the T3 cutoff exited 1 with zero
own firings. One same-session authenticated claude-print stream-json
capture (34 records) had no `result`, CR, or blank records, and stdout was
byte-identical to its transcript. The envelope set matched the prior pin;
the live capture carried the `api-request-shape`/`api-request-blob`/
`api-request` request-observability trio, `attachment:prompt_snapshot`
carrying tool schema objects, `agent_listing_delta` with
`builtInPluginTypes`, `auto_mode` with `finishExposedWork`, and
`skill_listing` with `digests`; `ai-title` records did not occur in this
capture (the count varies run-to-run) and `deferred_tools_delta` stayed in
the standing attachment set; a live `hook_success` attachment (the seeded
Stop hook's success record) joined the capture; `session_context.context`
arrived empty (the capture cwd was not a git repo); no tool-use or thinking
record appeared. The new sanitized 2.1.312 golden family uses
representatives from this capture (a live assistant record carrying
`requestRef` and a `serverClassifierRequest` key new versus the prior
sample), retains the older thinking/split case with `wireToolInputs`, and
keeps the blank/spaced-JSON/CRLF framing cases. Its expected bytes and
error objects were produced through the production reader and emitter.
On 2026-11-01 (claudepr-a628ef36, the scheduled drift-watch bead), all four
guarded probes ran against the concrete 2.1.316 binary and ended
`version-guard: verdict=single-version start=2.1.316 end=2.1.316`. Every
contract matched the prior pin again. Arm S was concurrent in 12/12 event
pairs across one invocation, with relay-first in 4/12. Arm D completed 5 of 5
denied-scenario runs — every run exited 0 and fired exactly one Stop with an
errored Bash result in each transcript. Arm T killed all 8 overrun firings
while all 4 sessions completed with replies at 5.1 s after Stop-hook start.
The dedicated TUI probe observed one Stop per turn at 0.6 s / 0.9 s, and
probe-claude-contracts T2 (multi-round tool use, two loaded sources)
completed both turns with two Stops per turn — one per loaded source
(33.5 s / 31.0 s). The allowed-tool TUI arm of probe-stop-toolallowed
completed both prompts at one Stop (29.5 s / 26.0 s); its Arm P print-mode
contract passed: one Stop, DONE, exit 0. probe-claude-contracts T1
(multi-round, print mode, exit 0) fired exactly one own Stop, and the T3
cutoff exited 1 with zero own firings. One
same-session authenticated claude-print stream-json capture (35 records) had
no `result`, CR, or blank records, and stdout was byte-identical to its
transcript. The envelope set matched the prior pin (`deferred_tools_delta`
and the `api-request` request-observability trio standing; a live
`hook_success` from the seeded Stop hook again), and this capture emitted two
live `ai-title` records (the 2.1.312 capture had none — the count varies
run-to-run); the sampled assistant record's envelope matched the prior sample
key-for-key (`requestRef` and `serverClassifierRequest` present); no tool-use
or thinking record appeared. The new sanitized 2.1.316 golden family uses
representatives from this capture (the live assistant record with its live
usage counts, plus both live `ai-title` records), retains the older
thinking/split case with `wireToolInputs`, and keeps the
blank/spaced-JSON/CRLF framing cases. Its expected bytes and error objects
were produced through the production reader and emitter.
On 2026-11-03 (claudepr-cd744f39, the scheduled drift-watch bead), all four
guarded probes ran against the concrete 2.1.317 binary and ended
`version-guard: verdict=single-version start=2.1.317 end=2.1.317`. Every
contract matched the prior pin again. Arm S was concurrent in 12 of 12 event
pairs across one invocation, with relay-first in 4 of 12. Arm D completed 5
of 5 denied-scenario runs — every run exited 0 and fired exactly one Stop
with an errored Bash result in each transcript. Arm T killed all 8 overrun
firings while all 4 sessions completed with replies at 5.1 s after Stop-hook
start. The dedicated TUI probe observed one Stop per turn at 9.5 s / 2.6 s,
and probe-claude-contracts T2 (multi-round tool use, two loaded sources)
completed both turns with two Stops per turn — one per loaded source
(60.5 s / 36.0 s). The allowed-tool TUI arm of probe-stop-toolallowed
completed its second prompt at one Stop (41.0 s) after a first prompt that
hit the documented zero-firing driver window (205.1 s — the re-run shape,
not a finding); its Arm P print-mode contract passed: one Stop, DONE,
exit 0. probe-claude-contracts T1 (multi-round, print mode, exit 0) fired
exactly one own Stop, and the T3 cutoff exited 1 with zero own firings. One
same-session authenticated claude-print stream-json capture (35 records) had
no `result`, CR, or blank records, and stdout was byte-identical to its
transcript. The envelope set matched the prior pin (the `api-request`
request-observability trio standing; a live `hook_success` from the seeded
Stop hook again, with a `stop_hook_summary` whose two sanitized hook entries
descend from the live project+relay pair), and this capture again emitted
the sampled assistant record's envelope matched the prior sample key-for-key
(`requestRef` and `serverClassifierRequest` present); no tool-use or
thinking record appeared. The new sanitized 2.1.317 golden family uses
representatives from this capture (the live assistant record with its live
usage counts, plus both live `ai-title` records), retains the older
thinking/split case with `wireToolInputs`, and keeps the blank/spaced-JSON
framing cases — the CR-trim framing case is not carried by the active
family (see the golden test's header note); the live `cost-state` records'
second `modelUsage` entry (this host's haiku-class title model) is dropped
per the family's single-model convention, keeping the live
`hasUnknownModelCost` flag so the total/entry gap stays internally
explained. Its expected bytes and error objects were produced through the
production reader and emitter.
On 2026-11-04 (claudepr-6d273894, the scheduled drift-watch bead — the
second consecutive daily re-pin), all four guarded probes ran against the
concrete 2.1.318 binary and ended
`version-guard: verdict=single-version start=2.1.318 end=2.1.318`. Every
contract matched the prior pin again. Arm S was concurrent in 12 of 12 event
pairs across one invocation, with relay-first in 6 of 12. Arm D completed 5
of 5 denied-scenario runs — every run exited 0 and fired exactly one Stop
with an errored Bash result in each transcript. Arm T killed all 8 overrun
firings while all 4 sessions completed with replies at 5.1 s after Stop-hook
start. The dedicated TUI probe observed one Stop per turn at 2.8 s / 2.1 s,
and probe-claude-contracts T2 (multi-round tool use, two loaded sources)
completed both turns with two Stops per turn — one per loaded source
(47.5 s / 33.0 s). The allowed-tool TUI arm of probe-stop-toolallowed
completed its second prompt at one Stop (46.0 s) after a first prompt that
hit the documented zero-firing driver window (205.1 s — the re-run shape,
not a finding); its Arm P print-mode contract passed: one Stop, DONE,
exit 0. probe-claude-contracts T1 (multi-round, print mode, exit 0) fired
exactly one own Stop, and the T3 cutoff exited 1 with zero own firings. One
same-session authenticated claude-print stream-json capture (36 records) had
no `result`, CR, or blank records, and stdout was byte-identical to its
transcript. The envelope set matched the prior pin (the `api-request`
request-observability trio standing; a live `assistant:thinking`/text split
pair sharing one `message.id`; this run seeded no Stop hook, so no live
`hook_success` — that forwarding case stays carried by the retained family
records), with one new envelope fact: assistant records now carry
`promptCacheRequested` (`"5m"` in this capture), a key absent from the
2.1.317 sample. The new sanitized 2.1.318 golden family uses representatives
from this capture (the live assistant record with its live usage counts and
the new key), retains the older thinking/tool-use history block with
`wireToolInputs`, and keeps the blank/spaced-JSON framing cases. Its
expected bytes and error objects are verified against the production reader
and emitter by the golden test.
On 2026-11-10 (claudepr-62b4de20, the scheduled drift-watch bead), all four
guarded probes ran against the concrete
2.1.321 binary and ended
`version-guard: verdict=single-version start=2.1.321 end=2.1.321`. Every
contract matched the prior pin again. Arm S was concurrent in 12 of 12 event
pairs across one invocation, with relay-first in 5 of 12. Arm D completed 5
of 5 denied-scenario runs — every run exited 0 and fired exactly one Stop
with an errored Bash result in each transcript. Arm T killed all 8 overrun
firings while all 4 sessions completed with replies at 5.1 s after Stop-hook
start. The dedicated TUI probe observed one Stop per turn at 2.4 s / 1.5 s,
and probe-claude-contracts T2 (multi-round tool use, two loaded sources)
completed both turns with two Stops per turn — one per loaded source
(42.0 s / 34.0 s). The allowed-tool TUI arm of probe-stop-toolallowed
completed both prompts at one Stop each (39.5 s / 29.0 s); its Arm P
print-mode contract passed: one Stop, DONE, exit 0. probe-claude-contracts
T1 (multi-round, print mode, exit 0) fired exactly one own Stop, and the T3
cutoff exited 1 with zero own firings. One same-session authenticated
claude-print stream-json capture (38 records) had no `result`, CR, or blank
records, and stdout was byte-identical to its transcript. The envelope set
matched the prior pin and added the live `mcp_instructions_delta`,
`credential_org`, and `deferred_tools_record` attachment types; the
`api-request` request-observability trio and `stop_hook_summary`/`turn_duration`
system records were present, and no live tool-use, thinking, `auto_mode`, or
`hook_success` record occurred. The assistant record retained the
`promptCacheRequested` key, with `"1h"` in this capture. The new sanitized
2.1.321 golden family uses representatives from this capture (the live
assistant record with its live usage counts), retains the older
thinking/tool-use history block with `wireToolInputs`, and keeps the
blank/spaced-JSON framing cases. Its expected bytes and error objects are
verified against the production reader and emitter by the golden test.

**Isolation:** every probe ran with `HOME` redirected into a throwaway
`mktemp` sandbox (fresh `.claude.json`, trust pre-seeded for the probe cwd
only). The host's real `~/.claude/settings.json` and `~/.claude.json` were
never read, copied, or modified. `~/.claude/.credentials.json`, when present,
was copied file-to-file into the throwaway sandbox; credential contents were
never printed. Probe hooks wrote only inside the sandbox; evidence below is
timestamps, source tags, and event names — no payload contents.

**Probe wiring:** two hook sources installed the same pair of hooks
(`SessionStart` + `Stop`), each appending `timestamp|tag|event` to one shared
log: a **project source** (`.claude/settings.json` in the probe cwd) and a
**`--settings` file** (the "relay" — what claude-print passes). Where a user
source was exercised, the sandbox `~/.claude/settings.json` carried the same
wiring. The settings schema used was claude-print's double-nested
`hooks.Stop[ { hooks: [ {type: "command", ...} ] } ]` form — accepted and
fired by every measured version (2.1.270, 2.1.281, 2.1.282, 2.1.285, 2.1.286, 2.1.287, 2.1.288, 2.1.289, 2.1.290, 2.1.292, 2.1.294, 2.1.296, 2.1.300, 2.1.301, 2.1.302, 2.1.303, 2.1.307, 2.1.308, 2.1.309, 2.1.311, 2.1.312, 2.1.316, 2.1.317, 2.1.318, 2.1.321, 2.1.322, 2.1.323, 2.1.325, 2.1.326, 2.1.327, 2.1.330, 2.1.331, 2.1.332, 2.1.333, 2.1.335), which also
live-verifies the Hook Installer §2 schema note.

On 2026-11-13 (claudepr-cda1493c, the scheduled drift-watch bead), all four
guarded probes ran against the concrete 2.1.323 binary and ended
`version-guard: verdict=single-version start=2.1.323 end=2.1.323`.
The merge and suppression contracts remained intact. Arm S observed 12 of 12
concurrent event pairs with relay first in 8 of 12; Arm D verified 5 of 5
denied-tool runs, each with one Stop; and Arm T killed 8 of 8 overrun hook
firings while 4 of 4 sessions completed. The dedicated TUI probe observed one
Stop per turn at 1.5 s / 1.5 s; the allowed-tool TUI arm completed both
prompts at one Stop each (30.1 s / 26.5 s). The T2 probe completed both
turns with two Stops each for two loaded sources (35.0 s / 31.0 s); T1
completed with one own Stop, and the max-turns cutoff exited 1 with zero own
Stops. An authenticated, sandboxed claude-print stream-json capture used the
same concrete binary: 41 records, stdout byte-identical to its transcript,
no `result`, CR, or blank records. The capture included the live
`session-owner`, `ai-title`, and `session_context.context.userEmail` shapes
(their values are sanitized in the golden); the stream reader continues to
forward records opaquely. The sanitized golden uses 2.1.323 records and
retains historical framing cases.

On 2026-11-14 (claudepr-9b168e53, the scheduled drift-watch bead), all four
guarded probes ran against the concrete 2.1.325 binary and ended
`version-guard: verdict=single-version start=2.1.325 end=2.1.325`. Every
contract matched the prior pin again. Arm S was concurrent in 12 of 12 event
pairs across one invocation, with relay-first in 1 of 12. Arm D completed 5
of 5 denied-scenario runs — every run exited 0 and fired exactly one Stop
with an errored Bash result in each transcript. Arm T killed all 8 overrun
firings while all 4 sessions completed with replies at 5.1 s after Stop-hook
start. The dedicated TUI probe observed one Stop per turn at 9.2 s / 1.9 s.
The allowed-tool TUI arm of probe-stop-toolallowed hit the documented
zero-firing driver window on both prompts (205.1 s each, zero firings — the
window shape of 2.1.312 and 2.1.319, historical; not a
rendered-reply-without-Stop finding); its Arm P print-mode contract passed:
one Stop, DONE, exit 0. probe-claude-contracts T2 (multi-round tool use, two
loaded sources) completed both turns with two Stops per turn — one per
loaded source (62.0 s / 41.5 s). probe-claude-contracts T1 (multi-round,
print mode, exit 0) fired exactly one own Stop, and the T3 cutoff exited 1
with zero own firings. One same-session authenticated claude-print
stream-json capture (35 records) had no `result`, CR, or blank records, and
stdout was byte-identical to its transcript. The envelope set matched the
prior pin with one new envelope fact: assistant records now carry `madeBy`
(`"model"`), a key absent from the 2.1.323 sample, while the sampled
assistant records dropped that sample's `serverClassifierRequest` and
`requestId` keys and its message-level
`container`/`context_management`/`diagnostics`/`input_transformations`
keys; the capture's two live assistant records were a thinking + text split
pair sharing one `message.id`, and the live thinking record carried
`thinkingDisplay` (`"updates"`) and `thinkingDurationMs`;
`promptCacheRequested` stayed present (`"5m"` in this capture). No
`session-owner` records and no `session_context.context.userEmail` occurred
in this capture (the env-auth shape; both forwarding cases stay in the
sanitized family from the prior captures), `session_context.context`
arrived empty again, and the capture carried two live `ai-title` records
and live `prompt_snapshot` attachments (two, carrying tool schema objects);
`mcp_instructions_delta`, `credential_org`, `auto_mode`, and
`deferred_tools_record` attachments did not occur this run and stay as
retained forwarding cases. The new sanitized 2.1.325 golden family uses
representatives from this capture (the live assistant split pair with its
live usage counts), retains the older tool-use history block with
`wireToolInputs`, and keeps the blank/spaced-JSON framing cases. Its
expected bytes and error objects are verified against the production reader
and emitter by the golden test.

On 2026-11-17 (claudepr-cc906f52, the scheduled drift-watch bead), all four
guarded probes ran against the concrete 2.1.326 binary and ended
`version-guard: verdict=single-version start=2.1.326 end=2.1.326`. Every
contract matched the prior pin again. Arm S was concurrent in 12 of 12 event
pairs across one invocation, with relay-first in 3 of 12. Arm D completed 5
of 5 denied-scenario runs — every run exited 0 and fired exactly one Stop
with an errored Bash result in each transcript. Arm T killed all 8 overrun
firings while all 4 sessions completed with replies at 5.1 s after Stop-hook
start. The dedicated TUI probe observed one Stop per turn at 17.7 s / 8.1 s.
The allowed-tool TUI arm of probe-stop-toolallowed hit the documented
zero-firing driver window on both prompts (205.1 s each, zero firings — the
window shape of 2.1.312, 2.1.319, and 2.1.325, historical; not a
rendered-reply-without-Stop finding); its Arm P print-mode contract passed:
one Stop, DONE, exit 0. probe-claude-contracts T2 (multi-round tool use, two
loaded sources) completed both turns with two Stops per turn — one per
loaded source (48.0 s / 33.5 s). probe-claude-contracts T1 (multi-round,
print mode, exit 0) fired exactly one own Stop, and the T3 cutoff exited 1
with zero own firings. One same-session authenticated claude-print
stream-json capture (33 records) had no `result`, CR, or blank records, and
stdout was byte-identical to its transcript. The envelope set matched the
prior pin with one recurring envelope fact: the sampled live assistant
record carries `serverClassifierRequest` again — present in the 2.1.323
sample, absent from the 2.1.325 sample — alongside the continuing
`madeBy`, `requestRef`, `promptCacheRequested` (`"5m"`), `effort`,
`perTurnEffort`, and `requestedModel` keys, and this capture's assistant was
a single text record (no split pair this run). The capture's
`session_context` attachment carried no `rendered`/`renderedRole` envelope
keys (the 2.1.325 sample had them — a run-shape delta recorded on the live
representative). No `session-owner`, `ai-title`, or `thinking` records
occurred in this capture (the 2.1.325 live thinking representative is
retained verbatim in the sanitized family), `session_context.context`
arrived empty again, and the capture carried two live `prompt_snapshot`
attachments (the second with tool schema objects and `cliPrefix`) and a
live `auto_mode` attachment — a forwarding case in the 2.1.325 family now
measured live. `mcp_instructions_delta`, `credential_org`, and
`deferred_tools_record` attachments did not occur this run and stay as
retained forwarding cases. The new sanitized 2.1.326 golden family uses
representatives from this capture (the live assistant record with its live
usage counts), retains the 2.1.325 thinking representative verbatim and the
older 2.1.282 tool-use history block with `wireToolInputs`, and keeps the
blank/spaced-JSON framing cases. Its expected bytes and error objects are
verified against the production reader and emitter by the golden test.

On 2026-11-18 (claudepr-8d4eb55f, the scheduled drift-watch bead), all four
guarded probes ran against the concrete 2.1.327 binary and ended
`version-guard: verdict=single-version start=2.1.327 end=2.1.327`. Every
contract matched the prior pin again. Arm S was concurrent in 12 of 12 event
pairs across one invocation, with relay-first in 4 of 12. Arm D completed 5
of 5 denied-scenario runs — every run exited 0 and fired exactly one Stop
with an errored Bash result in each transcript. Arm T killed all 8 overrun
firings while all 4 sessions completed with replies at 5.1 s after Stop-hook
start. The dedicated TUI probe observed one Stop per turn at 11.1 s / 6.0 s.
The allowed-tool TUI arm of probe-stop-toolallowed hit the documented
zero-firing driver window on both prompts (205.1 s each, zero firings — the
window shape of 2.1.312, 2.1.319, 2.1.325, and 2.1.326, historical; not a
rendered-reply-without-Stop finding); its Arm P print-mode contract passed:
one Stop, DONE, exit 0. probe-claude-contracts T2 (multi-round tool use, two
loaded sources) completed both turns with two Stops per turn — one per
loaded source (63.0 s / 39.5 s). probe-claude-contracts T1 (multi-round,
print mode, exit 0) fired exactly one own Stop, and the T3 cutoff exited 1
with zero own firings. One same-session authenticated claude-print
stream-json capture (36 records) had no `result`, CR, or blank records, and
stdout was byte-identical to its transcript. The envelope set matched the
prior pin with two recurring facts: the capture's assistant records were a
thinking + text split pair sharing one `message.id` (the live thinking
record carried `thinkingDisplay` (`"updates"`) and `thinkingDurationMs`
(621)), and two live `ai-title` records occurred (the 2.1.326 capture had
none — the count varies run-to-run). The sampled live assistant envelope
matched the 2.1.326 sample key-for-key (`serverClassifierRequest` present
again, alongside the continuing `madeBy`, `requestRef`,
`promptCacheRequested` (`"5m"`), `effort`, `perTurnEffort`, and
`requestedModel` keys). No `session-owner`, `mcp_instructions_delta`, or
`credential_org` records occurred in this capture (retained forwarding
cases, re-versioned), `session_context.context` arrived empty again, and
the capture carried two live `prompt_snapshot` attachments (the second with
tool schema objects and `cliPrefix`) and a live `auto_mode` attachment. The
live `cost-state` records carried two `modelUsage` entries —
`claude-sonnet-4-6` plus this host's glm title-class model — and the
title-model entry is dropped per the family's single-model convention (the
2.1.317 rule), keeping the live `hasUnknownModelCost` flag so the
total/entry gap stays internally explained. The new sanitized 2.1.327
golden family uses representatives from this capture (the live assistant
split pair with its live usage counts, the live thinking record, and both
live `ai-title` records), retains the older 2.1.282 tool-use history block
with `wireToolInputs`, and keeps the blank/spaced-JSON framing cases. Its
expected bytes and error objects are verified against the production reader
and emitter by the golden test.

On 2026-11-22 (claudepr-10667744, the scheduled drift-watch bead), all four
guarded probes ran against the concrete 2.1.330 binary and ended
`version-guard: verdict=single-version start=2.1.330 end=2.1.330`. Every
contract matched the prior pin again. Arm S was concurrent in 12 of 12 event
pairs across one invocation, with relay-first in 3 of 12. Arm D completed 5
of 5 denied-scenario runs — every run exited 0 and fired exactly one Stop
with an errored Bash result in each transcript. Arm T killed all 8 overrun
firings while all 4 sessions completed with replies at 5.1 s after Stop-hook
start. The dedicated TUI probe observed one Stop per turn at 12.1 s / 2.1 s.
The allowed-tool TUI arm of probe-stop-toolallowed hit the documented
zero-firing driver window on both prompts (205.1 s each, zero firings — the
window shape of 2.1.312, 2.1.319, 2.1.325, 2.1.326, and 2.1.327, historical;
not a rendered-reply-without-Stop finding); its Arm P print-mode contract
passed: one Stop, DONE, exit 0. probe-claude-contracts T2 (multi-round tool
use, two loaded sources) completed both turns with two Stops per turn — one
per loaded source (49.0 s / 32.0 s). probe-claude-contracts T1 (multi-round,
print mode, exit 0) fired exactly one own Stop, and the T3 cutoff exited 1
with zero own firings. One same-session authenticated claude-print
stream-json capture (34 records) had no `result`, CR, or blank records, and
stdout was byte-identical to its transcript. The envelope set matched the
prior pin with recurring facts and three deltas: the capture's assistant
records were again a thinking + text split pair sharing one `message.id`
(the live thinking record carried `thinkingDisplay` (`"updates"`) and
`thinkingDurationMs` (1334)), and the sampled live assistant envelope
matched the 2.1.327 sample key-for-key (`serverClassifierRequest` present,
alongside the continuing `madeBy`, `requestRef`, `promptCacheRequested`
(`"5m"`), `effort`, `perTurnEffort`, and `requestedModel` keys). No
`ai-title` records occurred in this capture (the count varies run-to-run;
the 2.1.327 capture had two — the retained forwarding case is re-versioned
in the sanitized family). The three deltas new versus the 2.1.327 sample:
the `environment` attachment's snapshot dropped `scratchpadDirectory`, the
`api-request-shape` record's `shape` field became an object (carrying the
system prompt texts and the tool objects, formerly a bare string), and the
`api-request-blob` record's `message` field became an object (`role` plus
`content` blocks, formerly a bare string). The live `cost-state` records
carried a single `claude-sonnet-4-6` `modelUsage` entry with
`hasUnknownModelCost` false this run (no title-model entry occurred, so the
2.1.317 single-model rule had nothing to drop). No `session-owner`,
`mcp_instructions_delta`, `credential_org`, or `deferred_tools_record`
records occurred in this capture (retained forwarding cases, re-versioned),
`session_context.context` arrived empty again, and the capture carried two
live `prompt_snapshot` attachments (the second with tool schema objects and
`cliPrefix`). The new sanitized 2.1.330 golden family uses representatives
from this capture (the live assistant split pair with its live usage counts
and the live thinking record), retains the older 2.1.282 tool-use history
block with `wireToolInputs`, and keeps the blank/spaced-JSON framing cases.
Its expected bytes and error objects are verified against the production
reader and emitter by the golden test.

On 2026-11-24 (claudepr-f0321ea0, the scheduled drift-watch bead), all four
guarded probes ran against the concrete 2.1.331 binary and ended
`version-guard: verdict=single-version start=2.1.331 end=2.1.331`. Every
contract matched the prior pin again. Arm S was concurrent in 12 of 12 event
pairs across one invocation, with relay-first in 4 of 12. Arm D completed
5 of 5 denied-scenario runs — every run exited 0 and fired exactly one Stop
with an errored Bash result in each transcript. Arm T killed all 8 overrun
firings while all 4 sessions completed with replies at 5.1 s after Stop-hook
start. The dedicated TUI probe observed one Stop per turn at 6.9 s / 8.8 s.
The allowed-tool TUI arm of probe-stop-toolallowed hit the documented zero-firing driver window on both prompts (205.1 s each, zero firings — the window shape of 2.1.312, 2.1.319, 2.1.325, 2.1.326, 2.1.327, and 2.1.330, historical; not a rendered-reply-without-Stop finding); its
Arm P print-mode contract passed: one Stop, DONE, exit 0. probe-claude-contracts
T2 (multi-round tool use, two loaded sources) completed both turns with two
Stops per turn — one per loaded source (45.5 s / 32.5 s). probe-claude-contracts
T1 (multi-round, print mode, exit 0) fired exactly one own Stop, and the T3
cutoff exited 1 with zero own firings. One same-session authenticated
claude-print stream-json capture (36 records) had no `result`, CR, or blank
records, and stdout was byte-identical to its transcript. The envelope set matched the prior pin with recurring facts and no new deltas: the capture's assistant records were again a thinking + text split pair sharing one `message.id` (the live thinking record carried `thinkingDisplay` (`"updates"`) and `thinkingDurationMs` (774)), and the sampled live assistant envelope matched the 2.1.330 sample key-for-key (`serverClassifierRequest` present, alongside the continuing `madeBy`, `requestRef`, `promptCacheRequested` (`"5m"`), `effort`, `perTurnEffort`, and `requestedModel` keys). Two live `ai-title` records occurred (the count varies run-to-run; the 2.1.330 capture had none — the retained forwarding case is re-versioned by the live pair). The standing 2.1.330 envelope facts held (the `environment` attachment's snapshot still drops `scratchpadDirectory`, the `api-request-shape` record's `shape` field remains an object, and the `api-request-blob` record's `message` field remains an object). The live `cost-state` records carried two `modelUsage` entries — `claude-sonnet-4-6` plus this host's glm title-class model — and the title-model entry is dropped per the family's single-model convention (the 2.1.317 rule), keeping the live `hasUnknownModelCost` flag (true this run) so the total/entry gap stays internally explained. No `session-owner`, `mcp_instructions_delta`, or `credential_org` records occurred in this capture (retained forwarding cases, re-versioned), `session_context.context` arrived empty again, and the capture carried two live `prompt_snapshot` attachments (the second with tool schema objects and `cliPrefix`) and a live `auto_mode` attachment. The
new sanitized 2.1.331 golden family uses representatives from this capture
(the live assistant split pair with its live usage counts and the live thinking record; two live ai-title records this run — the retained forwarding case re-versioned by the live pair), retains the older 2.1.282 tool-use history block with
`wireToolInputs`, and keeps the blank/spaced-JSON framing cases. Its expected
bytes and error objects are verified against the production reader and emitter
by the golden test.

On 2026-11-25 (claudepr-71048ad2, the scheduled drift-watch bead), all four
guarded probes ran against the concrete 2.1.332 binary and ended
`version-guard: verdict=single-version start=2.1.332 end=2.1.332`. Every
contract matched the prior pin again. Arm S was concurrent in 12 of 12 event
pairs across one invocation, with relay-first in 4 of 12. Arm D completed
5 of 5 denied-scenario runs — every run exited 0 and fired exactly one Stop
with an errored Bash result in each transcript. (Two earlier same-day
invocations were discarded as re-runs, not findings: each lost one Arm D run
to a `--max-turns` cutoff — exit 1, zero Stops, the measured cutoff contract
— and the whole invocation was re-run per the documented re-run rule.)
Arm T killed all 8 overrun firings while all 4 sessions completed with replies
at 5.1 s after Stop-hook start. The dedicated TUI probe observed one Stop per
turn at 6.8 s / 2.1 s. The allowed-tool TUI arm of probe-stop-toolallowed hit
the documented zero-firing driver window on both prompts (205.1 s each, zero
firings — the window shape of 2.1.331, 2.1.330, 2.1.312, 2.1.319, 2.1.325,
2.1.326, and 2.1.327, historical; not a rendered-reply-without-Stop finding);
its Arm P print-mode contract passed: one Stop, DONE, exit 0.
probe-claude-contracts T2 (multi-round tool use, two loaded sources)
completed both turns with two Stops per turn — one per loaded source
(47.0 s / 35.5 s). probe-claude-contracts T1 (multi-round, print mode,
exit 0) fired exactly one own Stop, and the T3 cutoff exited 1 with zero own
firings. One same-session authenticated claude-print stream-json capture
(36 records) had no `result`, CR, or blank records, and stdout was
byte-identical to its transcript. The envelope set matched the prior pin with
recurring facts and no new deltas: the capture's assistant records were again
a thinking + text split pair sharing one `message.id` (the live thinking
record carried `thinkingDisplay` (`"updates"`) and `thinkingDurationMs`
(180)), and the sampled live assistant envelope matched the 2.1.331 sample
key-for-key (`serverClassifierRequest` present, alongside the continuing
`madeBy`, `requestRef`, `promptCacheRequested` (`"5m"`), `effort`,
`perTurnEffort`, and `requestedModel` keys). Two live `ai-title` records
occurred (the count varies run-to-run; the retained forwarding case is
re-versioned by the live pair). The standing envelope facts held (the
`environment` attachment's snapshot still drops `scratchpadDirectory`, the
`api-request-shape` record's `shape` field remains an object, and the
`api-request-blob` record's `message` field remains an object). The live
`cost-state` records carried two `modelUsage` entries — `claude-sonnet-4-6`
plus this host's glm title-class model — and the title-model entry is dropped
per the family's single-model convention (the 2.1.317 rule), keeping the live
`hasUnknownModelCost` flag (true this run) so the total/entry gap stays
internally explained. No `session-owner`, `mcp_instructions_delta`, or
`credential_org` records occurred in this capture (retained forwarding cases,
re-versioned), `session_context.context` arrived empty again, and the capture
carried two live `prompt_snapshot` attachments (the second with tool schema
objects and `cliPrefix`) and a live `auto_mode` attachment. The new sanitized
2.1.332 golden family uses representatives from this capture (the live
assistant split pair with its live usage counts and the live thinking record;
two live ai-title records this run — the retained forwarding case
re-versioned by the live pair), retains the older 2.1.282 tool-use history
block with `wireToolInputs`, and keeps the blank/spaced-JSON framing cases.
Its expected bytes and error objects are verified against the production
reader and emitter by the golden test.

On 2026-12-01 (claudepr-014e1af6, the scheduled drift-watch bead), all four
guarded probes ran against the concrete 2.1.333 binary and ended
`version-guard: verdict=single-version start=2.1.333 end=2.1.333`. Every
contract matched the prior pin again. Arm S was concurrent in 12 of 12 event
pairs across one invocation, with relay-first in 8 of 12. Arm D completed
5 of 5 denied-scenario runs — every run exited 0 and fired exactly one Stop
with an errored Bash result in each transcript (one invocation, no discarded
re-runs). Arm T killed all 8 overrun firings while all 4 sessions completed
with replies at 5.1 s after Stop-hook start. The dedicated TUI probe observed
one Stop per turn at 8.1 s / 2.1 s. The allowed-tool TUI arm of
probe-stop-toolallowed hit the documented zero-firing driver window on both
prompts (205.1 s each, zero firings — the window shape of 2.1.332, 2.1.331,
2.1.330, 2.1.312, 2.1.319, 2.1.325, 2.1.326, and 2.1.327, historical; not a
rendered-reply-without-Stop finding); its Arm P print-mode contract passed:
one Stop, DONE, exit 0.
probe-claude-contracts T2 (multi-round tool use, two loaded sources)
completed both turns with two Stops per turn — one per loaded source
(43.5 s / 33.0 s). probe-claude-contracts T1 (multi-round, print mode,
exit 0) fired exactly one own Stop, and the T3 cutoff exited 1 with zero own
firings. One same-session authenticated claude-print stream-json capture
(34 records) had no `result`, CR, or blank records, and stdout was
byte-identical to its transcript. The envelope set matched the prior pin with
recurring facts and no new assistant-record deltas: the capture's assistant
records were again a thinking + text split pair sharing one `message.id` (the
live thinking record carried `thinkingDisplay` (`"updates"`) and
`thinkingDurationMs` (378)), and the sampled assistant record envelope
matched the 2.1.332 sample key-for-key (`serverClassifierRequest` present,
alongside the continuing `madeBy`, `requestRef`, `promptCacheRequested`
(`"5m"`), `effort`, `perTurnEffort`, and `requestedModel` keys). No live
`ai-title` records occurred this run (the count varies run-to-run; the
retained forwarding case is re-versioned, the same shape as the 2.1.330
capture, historical). The standing envelope facts held (the `environment`
attachment's snapshot still drops `scratchpadDirectory`, the
`api-request-shape` record's `shape` field remains an object, and the
`api-request-blob` record's `message` field remains an object). The live
`cost-state` records carried a single `claude-sonnet-4-6` `modelUsage` entry
— no title-model entry this run, so the 2.1.317 single-model convention had
nothing to drop and the live `hasUnknownModelCost` flag is false this run.
The live `api-request` record additionally carried `echoWireToolInputs`
(`false`) and a `thread` object (`{"type":"none"}`) that the prior golden
record lacks — recorded in the new family (whether 2.1.333-introduced or
session-shape-dependent, they are part of this capture's shape). No
`session-owner`, `mcp_instructions_delta`, or `credential_org` records
occurred in this capture (retained forwarding cases, re-versioned),
`session_context.context` arrived empty again, and the capture carried two
live `prompt_snapshot` attachments (the second with tool schema objects and
`cliPrefix`) and a live `auto_mode` attachment. The new sanitized
2.1.333 golden family uses representatives from this capture (the live
assistant split pair with its live usage counts and the live thinking
record; the live api-request record with its two new fields; the live
cost-state pair with the single model entry and `hasUnknownModelCost`
false), retains the older 2.1.282 tool-use history block with
`wireToolInputs`, and keeps the blank/spaced-JSON framing cases. Its
expected bytes and error objects are verified against the production
reader and emitter by the golden test.

On 2026-12-03 (claudepr-a28dd9c5, the scheduled drift-watch bead), all four
guarded probes ran against the concrete 2.1.335 binary and ended
`version-guard: verdict=single-version start=2.1.335 end=2.1.335`. Every
contract matched the prior pin again. Arm S was concurrent in 12 of 12 event
pairs across one invocation, with relay-first in 4 of 12. Arm D completed
5 of 5 denied-scenario runs — every run exited 0 and fired exactly one Stop
with an errored Bash result in each transcript (one invocation, no discarded
re-runs). Arm T killed all 8 overrun firings while all 4 sessions completed
with replies at 5.1 s after Stop-hook start. The dedicated TUI probe observed
one Stop per turn at 13.0 s / 7.8 s. The allowed-tool TUI arm of
probe-stop-toolallowed hit the documented zero-firing driver window on both
prompts (205.1 s each, zero firings — the window shape of 2.1.333, 2.1.332,
2.1.331, 2.1.330, 2.1.312, 2.1.319, 2.1.325, 2.1.326, and 2.1.327,
historical; not a
rendered-reply-without-Stop finding); its Arm P print-mode contract passed:
one Stop, DONE, exit 0.
probe-claude-contracts T2 (multi-round tool use, two loaded sources)
completed both turns with two Stops per turn — one per loaded source
(62.5 s / 39.5 s). probe-claude-contracts T1 (multi-round, print mode,
exit 0) fired exactly one own Stop, and the T3 cutoff exited 1 with zero own
firings. One same-session authenticated claude-print stream-json capture
(34 records) had no `result`, CR, or blank records, and stdout was
byte-identical to its transcript. The envelope set matched the prior pin with
recurring facts and no new assistant-record deltas: the capture's assistant
records were again a thinking + text split pair sharing one `message.id` (the
live thinking record carried `thinkingDisplay` (`"updates"`) and
`thinkingDurationMs` (246)), and the sampled assistant record envelope
matched the 2.1.333 sample key-for-key (`serverClassifierRequest` present,
alongside the continuing `madeBy`, `requestRef`, `promptCacheRequested`
(`"5m"`), `effort`, `perTurnEffort`, and `requestedModel` keys). No live
`ai-title` records occurred this run (the count varies run-to-run; the
retained forwarding case is re-versioned, the same shape as the 2.1.330 and
2.1.333 captures, historical). The standing envelope facts held (the
`environment` attachment's snapshot still drops `scratchpadDirectory`, the
`api-request-shape` record's `shape` field remains an object, and the
`api-request-blob` record's `message` field remains an object). The live
`cost-state` records carried a single `claude-sonnet-4-6` `modelUsage` entry
— no title-model entry this run, so the 2.1.317 single-model convention had
nothing to drop and the live `hasUnknownModelCost` flag is false this run.
The live `api-request` record again carried `echoWireToolInputs` (`false`)
and a `thread` object (`{"type":"none"}`), as recorded in the 2.1.333
family. No
`session-owner`, `mcp_instructions_delta`, or `credential_org` records
occurred in this capture (retained forwarding cases, re-versioned),
`session_context.context` arrived empty again, and the capture carried two
live `prompt_snapshot` attachments (the second with tool schema objects and
`cliPrefix`) and a live `auto_mode` attachment. The new sanitized
2.1.335 golden family uses representatives from this capture (the live
assistant split pair with its live usage counts and the live thinking
record), retains the older 2.1.282 tool-use history block with
`wireToolInputs`, and keeps the blank/spaced-JSON framing cases. Its
expected bytes and error objects are verified against the production
reader and emitter by the golden test.

On 2026-12-04 (claudepr-42591332), all four guarded probes ended
`version-guard: verdict=single-version start=2.1.336 end=2.1.336` against
one concrete binary. The merge and suppression probes passed; Arm S observed
12 of 12 concurrent source pairs, with relay first in 2 of 12. Arm D verified
an errored Bash result and exactly one Stop in each of five completed denied
runs. Arm T killed all eight overrun firings and completed all four replies
5.1 s after each Stop-hook start. The dedicated TUI probe recorded one Stop
per turn at 0.9 s / 1.0 s; the allowed-tool TUI arm completed at 30.5 s /
26.0 s with one Stop each, and the two-source T2 arm recorded two Stops per
turn at 34.0 s / 31.0 s. The multi-round print run finished with one own
Stop; the max-turns cutoff exited 1 with no own Stop. In the same pinned
session an authenticated sandboxed claude-print stream-json PTY capture
produced 41 records, with stdout byte-identical to its transcript and no
`result`, CR, or blank records. New live envelopes were two
`data-flow-records` entries and `requestId` / `dataFlowOn` fields on the
assistant record; the reader still forwarded every record opaquely. The
regenerated sanitized golden family includes those shapes and retains the
prior thinking, tool-use, `mcp_instructions_delta`, and
`deferred_tools_record` forwarding cases as history.

On 2026-12-05 (claudepr-335d2f43), all four guarded probes ended
`version-guard: verdict=single-version start=2.1.337 end=2.1.337` against
one concrete binary. The merge and suppression probes passed; Arm S observed
12 of 12 concurrent source pairs, with relay first in 5 of 12. Arm D verified
an errored Bash result and exactly one Stop in each of five completed denied
runs. Arm T killed all eight overrun firings and completed all four replies
5.1 s after each Stop-hook start. The dedicated TUI probe recorded one Stop
per turn at 9.9 s / 7.7 s; the allowed-tool TUI arm hit the documented
zero-firing driver window on both prompts (205.1 s each, zero firings), and
the two-source T2 arm recorded two Stops per turn at 57.0 s / 38.5 s. The
multi-round print run finished with one own Stop; the max-turns cutoff
exited 1 with no own Stop. In the same pinned session an authenticated
sandboxed claude-print stream-json PTY capture produced 39 records, with
stdout byte-identical to its transcript and no `result`, CR, or blank
records. Three new `api-request-route` records appeared (one per turn start,
carrying the route's `provider` and `credential`); the 2.1.336-era
`dataFlowOn` envelope key and the assistant `requestId` field did not recur
(the live pair kept `requestRef`, `serverClassifierRequest`,
`promptCacheRequested`, `effort`/`perTurnEffort`, `requestedModel`, and
`madeBy`, key-for-key the 2.1.335 sample), no live `session-owner` or
`data-flow-records` records occurred, and the reader still forwarded every
record opaquely. The regenerated sanitized golden family carries the new
route records and retains the prior data-flow-records pair, thinking,
tool-use, `mcp_instructions_delta`, `deferred_tools_record`, and
`session-owner` forwarding cases as history.

On 2026-12-09 (claudepr-ff133d72, historical), all four guarded probes ended
`version-guard: verdict=single-version start=2.1.340 end=2.1.340` against
one concrete binary. The merge and suppression probes passed; Arm S observed
12 of 12 concurrent source pairs, with relay first in 5 of 12. Arm D verified
an errored Bash result and exactly one Stop in each of five completed denied
runs. Arm T killed all eight overrun firings and completed all four replies
5.1 s after each Stop-hook start. The dedicated TUI probe recorded one Stop
per turn at 0.9 s / 1.2 s; the allowed-tool TUI arm completed both prompts at
one Stop each, and the two-source T2 arm recorded two Stops per turn. The
multi-round print run finished with one own Stop; the max-turns cutoff
exited 1 with no own Stop. In the same pinned session an authenticated
sandboxed claude-print stream-json capture supplied 46 transcript records;
the live stdout records were byte-identical to that transcript before the
teardown timeout, with no CR or blank records. The live envelope included
`dataFlowOn`, assistant `requestId`, `session-owner`, and
`data-flow-records`; the sanitized golden family preserves those live record
families and retains historical forwarding cases. The production reader and
emitter replayed the sanitized bytes and generated error objects.


On 2026-12-10 (claudepr-2f2073ad), all four guarded probes ended
`version-guard: verdict=single-version start=2.1.341 end=2.1.341` against
one concrete binary. The merge and suppression probes passed and
`--setting-sources=none` remained rejected. Arm S observed 12 of 12
concurrent source pairs, with relay first in 5 of 12. Arm D verified an
errored Bash result and exactly one Stop in each of five completed denied
runs. Arm T killed all eight overrun firings and completed all four replies
5.1 s after each Stop-hook start. The dedicated TUI probe recorded one Stop
per turn with both replies rendered at 1.2 s / 1.2 s; the allowed-tool print
arm fired one Stop and its TUI arm completed both turns at one Stop each
(29.5 s / 26.0 s). The multi-round print run finished with one own Stop;
the max-turns cutoff exited 1 with no own Stop; the two-source T2 arm
recorded two Stops per turn at 35.0 s / 31.0 s. In the same pinned session
an authenticated sandboxed claude-print stream-json capture supplied 52
transcript records; live stdout was byte-identical to that transcript,
with no `result`, CR, or blank records. The live envelope included
`dataFlowOn`, assistant `requestId`, `session-owner`, `tools-used`,
`mcp_instructions_delta`, `deferred_tools_record`, `credential_org`, and
`agent_listing_delta`; the capture did not emit `data-flow-records`, so the
sanitized active golden retains two historical data-flow-records records.
The production reader and emitter generated the sanitized replay bytes and
error objects.

On 2026-12-11 (claudepr-c93c0909), all four guarded probes ended
`version-guard: verdict=single-version start=2.1.345 end=2.1.345` against
one concrete binary. The merge and suppression probes passed and
`--setting-sources=none` remained rejected. Arm S observed 12 of 12
concurrent source pairs, with relay first in 6 of 12. Arm D verified an
errored Bash result and exactly one Stop in each of five completed denied
runs. Arm T killed all eight overrun firings and completed all four replies
5.1 s after each Stop-hook start. The dedicated TUI probe recorded one Stop
per turn with both replies rendered at 0.9 s / 0.9 s; the allowed-tool print
arm fired one Stop and its TUI arm completed both turns at one Stop each
(29.5 s / 26.0 s). The multi-round print run finished with one own Stop;
the max-turns cutoff exited 1 with no own Stop; the two-source T2 arm
recorded two Stops per turn at 33.5 s / 31.0 s. In the same pinned session
an authenticated sandboxed claude-print stream-json capture supplied 57
transcript records; live stdout was byte-identical to that transcript,
with no `result`, CR, or blank records. The live envelope included
`dataFlowOn`, assistant `requestId` and `wireToolInputs`, `session-owner`,
`tools-used`, `mcp_instructions_delta`, `deferred_tools_record`,
`credential_org`, `agent_listing_delta`, and three live `data-flow-records`
records. The production reader and emitter generated the sanitized replay
bytes and error objects.

On 2026-12-25 (claudepr-984ed2d5), all four guarded probes ended
`version-guard: verdict=single-version start=2.1.358 end=2.1.358` against
one concrete binary. The merge and suppression probes passed and
`--setting-sources=none` remained rejected. Arm S observed 12 of 12
concurrent source pairs, with relay first in 9 of 12. Arm D verified an
errored Bash result and exactly one Stop in each of five completed denied
runs. Arm T killed all eight overrun firings and completed all four replies
5.1 s after each Stop-hook start. The dedicated TUI probe recorded one Stop
per turn with both replies rendered at 1.8 s / 1.2 s; the allowed-tool print
arm completed with one Stop and a final message beginning `DONE` at exit 0,
and its TUI arm fired one Stop per turn (28.5 s / 26.5 s). The multi-round
print run finished with one own Stop; the max-turns cutoff exited 1 with no
own Stop; the two-source T2 arm recorded two Stops per turn at 34.5 s /
31.5 s. In the same pinned session an authenticated sandboxed claude-print
stream-json capture supplied 52 transcript records (byte-identical stdout
and transcript, no `result`, CR, or blank records). The capture emitted
the same record families as the 2.1.357 capture; the committed golden family
re-versions the 2.1.357 sanitized family, and the reader forwards them opaquely.

The prior 2.1.357 run (2026-12-23, claudepr-d4e65167, historical):
all four guarded probes ended `version-guard: verdict=single-version start=2.1.357 end=2.1.357` against
one concrete binary. The merge and suppression probes passed and
`--setting-sources=none` remained rejected. Arm S observed 12 of 12
concurrent source pairs, with relay first in 5 of 12. Arm D verified an
errored Bash result and exactly one Stop in each of five completed denied
runs. Arm T killed all eight overrun firings and completed all four replies
5.1 s after each Stop-hook start. The dedicated TUI probe recorded one Stop
per turn at 1.5 s / 1.5 s; the allowed-tool TUI arm fired one Stop per turn
(29.5 s / 26.0 s); the two-source T2 arm recorded two Stops per turn at
34.0 s / 31.0 s. The authenticated stream-json capture supplied 52
transcript records.

The prior 2.1.356 run (2026-12-22, claudepr-5d5e2437, historical):
all four guarded probes ended `version-guard: verdict=single-version start=2.1.356 end=2.1.356` against
one concrete binary. The merge and suppression probes passed and
`--setting-sources=none` remained rejected. Arm S observed 12 of 12
concurrent source pairs, with relay first in 7 of 12. Arm D verified an
errored Bash result and exactly one Stop in each of five completed denied
runs. Arm T killed all eight overrun firings and completed all four replies
5.1 s after each Stop-hook start. The dedicated TUI probe recorded one Stop
per turn at 1.5 s / 0.9 s; the allowed-tool TUI arm fired one Stop per turn
(29.0 s / 26.0 s); the two-source T2 arm recorded two Stops per turn at
33.5 s / 31.0 s. The authenticated stream-json capture supplied 52
transcript records.

The prior 2.1.355 run (2026-12-22, claudepr-8d178217, historical):
all four guarded probes ended `version-guard: verdict=single-version start=2.1.355 end=2.1.355` against
one concrete binary. The merge and suppression probes passed and
`--setting-sources=none` remained rejected. Arm S observed 12 of 12
concurrent source pairs, with relay first in 9 of 12. Arm D verified an
errored Bash result and exactly one Stop in each of five completed denied
runs. Arm T killed all eight overrun firings and completed all four replies
5.1 s after each Stop-hook start. The dedicated TUI probe recorded one Stop
per turn at 1.5 s / 0.9 s; the allowed-tool TUI arm fired one Stop per turn
(28.5 s / 26.0 s); the two-source T2 arm recorded two Stops per turn at
33.5 s / 31.0 s. The authenticated stream-json capture supplied 52
transcript records.

The prior 2.1.354 run (2026-12-21, claudepr-e9db9e79, historical):
all four guarded probes ended `version-guard: verdict=single-version start=2.1.354 end=2.1.354` against
one concrete binary. The merge and suppression probes passed and
`--setting-sources=none` remained rejected. Arm S observed 12 of 12
concurrent source pairs, with relay first in 5 of 12. Arm D verified an
errored Bash result and exactly one Stop in each of five completed denied
runs. Arm T killed all eight overrun firings and completed all four replies
5.1 s after each Stop-hook start. The dedicated TUI probe recorded one Stop
per turn at 2.5 s / 1.8 s; the allowed-tool print arm completed with one
Stop and its TUI arm hit the documented zero-firing driver window on both
prompts (205.1 s each, zero firings); the two-source T2 arm recorded two
Stops per turn at 65.5 s / 32.0 s. The authenticated stream-json capture
supplied 40 transcript records.

The prior 2.1.353 run (2026-12-18, claudepr-c74aafcd, historical):
all four guarded probes ended `version-guard: verdict=single-version start=2.1.353 end=2.1.353` against
one concrete binary. The merge and suppression probes passed and
`--setting-sources=none` remained rejected. Arm S observed 12 of 12
concurrent source pairs, with relay first in 7 of 12. Arm D verified an
errored Bash result and exactly one Stop in each of five completed denied
runs. Arm T killed all eight overrun firings and completed all four replies
5.1 s after each Stop-hook start. The dedicated TUI probe recorded one Stop
per turn at 1.5 s / 0.9 s; the allowed-tool print arm completed with one
Stop and its TUI arm fired one Stop per turn (30.0 s / 26.0 s); the
two-source T2 arm recorded two Stops per turn at 34.0 s / 31.0 s. The
authenticated stream-json capture supplied 52 transcript records.

The prior 2.1.352 run (2026-12-17, claudepr-fc64e305, historical):
all four guarded probes ended `version-guard: verdict=single-version start=2.1.352 end=2.1.352` against
one concrete binary. The merge and suppression probes passed and
`--setting-sources=none` remained rejected. Arm S observed 12 of 12
concurrent source pairs, with relay first in 6 of 12. Arm D verified an
errored Bash result and exactly one Stop in each of five completed denied
runs. Arm T killed all eight overrun firings and completed all four replies
5.1 s after each Stop-hook start. The dedicated TUI probe recorded one Stop
per turn at 0.9 s / 0.6 s; the allowed-tool print arm completed with one
Stop and its TUI arm fired one Stop per turn (31.0 s / 26.0 s); the
two-source T2 arm recorded two Stops per turn at 35.5 s / 31.0 s. The
authenticated stream-json capture supplied 47 transcript records.

On 2026-12-16 (claudepr-270ad45c), all four guarded probes ended
`version-guard: verdict=single-version start=2.1.351 end=2.1.351` against
one concrete binary. The merge and suppression probes passed and
`--setting-sources=none` remained rejected. Arm S observed 12 of 12
concurrent source pairs, with relay first in 8 of 12. Arm D verified an
errored Bash result and exactly one Stop in each of five completed denied
runs. Arm T killed all eight overrun firings and completed all four replies
5.1 s after each Stop-hook start. The dedicated TUI probe recorded one Stop
per turn with both replies rendered at 0.9 s / 0.9 s; the allowed-tool print
arm completed with one Stop and a final message beginning `DONE` at exit 0,
and its TUI arm fired one Stop per turn (29.5 s / 26.0 s). The multi-round
print run finished with one own Stop; the max-turns cutoff exited 1 with no
own Stop; the two-source T2 arm recorded two Stops per turn at 34.0 s /
31.0 s. In the same pinned session an authenticated sandboxed claude-print
stream-json capture supplied 47 transcript records (byte-identical stdout
and transcript, no `result`, CR, or blank records). The 2.1.350 sanitized
family was re-versioned in place.

The prior 2.1.350 run (2026-12-16, claudepr-1e2725b6, historical):
all four guarded probes ended
`version-guard: verdict=single-version start=2.1.350 end=2.1.350` against
one concrete binary. The merge and suppression probes passed and
`--setting-sources=none` remained rejected. Arm S observed 12 of 12
concurrent source pairs, with relay first in 6 of 12. Arm D verified an
errored Bash result and exactly one Stop in each of five completed denied
runs. Arm T killed all eight overrun firings and completed all four replies
5.1 s after each Stop-hook start. The dedicated TUI probe recorded one Stop
per turn with both replies rendered at 2.1 s / 2.1 s; the allowed-tool print
arm completed with one Stop and a `DONE` final message at exit 0, while the
same probe's allowed-tool TUI arm hit the documented zero-firing driver
window (both prompts, 205.1 s, zero firings — the window shape of 2.1.312,
2.1.319, 2.1.325, 2.1.326, 2.1.327, 2.1.330, and 2.1.346, historical; not a
rendered-reply-without-Stop finding — the TUI once-per-turn contract is
carried by the dedicated probe). The multi-round print run finished with one
own Stop; the max-turns cutoff exited 1 with no own Stop; the two-source T2
arm recorded two Stops per turn at 36.0 s / 31.5 s. In the same pinned
session an authenticated sandboxed claude-print stream-json capture supplied
38 transcript records (byte-identical stdout and transcript, no `result`,
CR, or blank records); `session-owner`, `ai-title`, and `data-flow-records`
did not occur in this capture (their counts vary run-to-run) and the
`credential_org`, `deferred_tools_record`, and `mcp_instructions_delta`
attachments were likewise absent. The 2.1.349 sanitized family was
re-versioned in place. (An earlier same-session edge invocation was
discarded whole: its Arm D3 hit the `--max-turns` cutoff — the documented
Arm D re-run shape — before Arm D completed; a clean re-run supplied the
edge evidence above.)

The prior 2.1.349 run (2026-12-16, claudepr-5a50527f, historical):
all four guarded probes ended
`version-guard: verdict=single-version start=2.1.349 end=2.1.349` against
one concrete binary. The merge and suppression probes passed and
`--setting-sources=none` remained rejected. Arm S observed 12 of 12
concurrent source pairs, with relay first in 8 of 12. Arm D verified an
errored Bash result and exactly one Stop in each of five completed denied
runs. Arm T killed all eight overrun firings and completed all four replies
5.1 s after each Stop-hook start. The dedicated TUI probe recorded one Stop
per turn with both replies rendered at 0.9 s / 0.9 s; the allowed-tool print
and TUI arms completed with one Stop per completed turn, the TUI prompts at
31.0 s / 26.0 s. The multi-round print run finished with one own Stop; the
max-turns cutoff exited 1 with no own Stop; the two-source T2 arm recorded
two Stops per turn at 35.5 s / 31.0 s. In the same pinned session an
authenticated sandboxed claude-print stream-json capture supplied 47
transcript records at the same per-type counts as the 2.1.348 capture; live
stdout was byte-identical to the transcript. The 2.1.348 sanitized family was
re-versioned in place.

The prior 2.1.348 run (2026-12-15, claudepr-760fe42c, historical):
all four guarded probes ended
`version-guard: verdict=single-version start=2.1.348 end=2.1.348` against
one concrete binary. The merge and suppression probes passed and
`--setting-sources=none` remained rejected. Arm S observed 12 of 12
concurrent source pairs, with relay first in 8 of 12. Arm D verified an
errored Bash result and exactly one Stop in each of five completed denied
runs. Arm T killed all eight overrun firings and completed all four replies
5.1 s (5.2 s in one run) after each Stop-hook start. The dedicated TUI probe recorded one Stop
per turn with both replies rendered at 0.9 s / 0.9 s; the allowed-tool print
and TUI arms completed with one Stop per completed turn, the TUI prompts at
30.0 s / 26.0 s. The multi-round print run finished with one own Stop; the
max-turns cutoff exited 1 with no own Stop; the two-source T2 arm recorded
two Stops per turn at 35.5 s / 31.0 s. In the same pinned session an
authenticated sandboxed claude-print stream-json capture supplied 47
transcript records; the 2.1.347 sanitized family was re-versioned in place
(its 46 records forward opaquely; the live capture differed only in two
more attachment records and one fewer api-request-blob). The production reader and emitter
generated the sanitized replay bytes and error objects.

The prior 2.1.347 run (2026-12-15, claudepr-9cc40047, historical):
all four guarded probes ended
`version-guard: verdict=single-version start=2.1.347 end=2.1.347` against
one concrete binary. The merge and suppression probes passed and
`--setting-sources=none` remained rejected. Arm S observed 12 of 12
concurrent source pairs, with relay first in 3 of 12. Arm D verified an
errored Bash result and exactly one Stop in each of five completed denied
runs. Arm T killed all eight overrun firings and completed all four replies
5.1 s after each Stop-hook start. The dedicated TUI probe recorded one Stop
per turn with both replies rendered at 0.9 s / 0.9 s; the allowed-tool print
and TUI arms completed with one Stop per completed turn at 28.5 s and
28.5 s / 26.0 s. The multi-round print run finished with one own Stop; the
max-turns cutoff exited 1 with no own Stop; the two-source T2 arm recorded
two Stops per turn at 33.5 s / 31.0 s. In the same pinned session an
authenticated sandboxed claude-print stream-json capture supplied 46
transcript records; live stdout was byte-identical to the transcript, with
no `result`, CR, or blank records. The production reader and emitter
generated the sanitized replay bytes and error objects.

## PO-1 / OQ-1 — `--settings` merge: CONFIRMED; firing order: NOT CONTRACTUAL

Evidence (2.1.358; P2: project source + `--settings`; P6: user source +
`--settings`; each a real completed `claude -p` turn):

| Run | Event | Firings in order |
|---|---|---|
| P2 | SessionStart | project → relay-settings |
| P2 | Stop | project → relay-settings |
| P6 | SessionStart | relay-settings → user (project also loaded; its position is not printed by the probe's `user|relay-settings` log filter) |
| P6 | Stop | user → relay-settings (project also loaded; position not printed) |

- `--settings <file>` hooks fire **alongside** standard-source hooks — merge,
  not replace. Every loaded source fired on every event. PO-1's
  in-process-merge fallback is not needed.
- **Order across sources is not a contract.** On 2.1.358 the ordinary pairs
  showed every loaded source firing in each event (P2's SessionStart and Stop
  pairs 2 ms and 2 ms apart, project first in both this time; P6 one Stop per source). The prior 2.1.357 run (2026-12-23,
  claudepr-d4e65167, historical) also showed every loaded source firing, with
  its P2 pairs 2 ms and 2 ms apart, relay first. The prior 2.1.356 run (2026-12-22,
  claudepr-5d5e2437, historical) also showed every loaded source firing, with
  its P2 pairs 2 ms and 2 ms apart. The prior 2.1.355 run (2026-12-22,
  claudepr-8d178217, historical) also showed every loaded source firing, with
  its P2 pairs 4 ms and 2 ms apart. The prior 2.1.354 run (2026-12-21,
  claudepr-e9db9e79, historical) also showed every loaded source firing, with
  its P2 pairs 2 ms and 2 ms apart. The prior 2.1.353 run (2026-12-18,
  claudepr-c74aafcd, historical) also showed every loaded source firing, with
  its P2 pairs 5 ms and 3 ms apart. The prior 2.1.345 run (2026-12-11,
  claudepr-c93c0909, historical) also showed every loaded source firing,
  with its P2 pairs 2 ms and 2 ms apart. The prior 2.1.337 run (2026-12-05,
  claudepr-335d2f43, historical) also showed every loaded source firing,
  with its P2 pairs 2 ms and 2 ms apart. The prior 2.1.336 run (2026-12-04,
  claudepr-42591332, historical) also showed every loaded source firing,
  with its P2 pairs 2 ms and 2 ms apart. The prior 2.1.333 run (2026-12-01,
  claudepr-014e1af6, historical) also showed every loaded source firing,
  with its P2 pairs 8 ms and 2 ms apart. The prior 2.1.332 run (2026-11-25,
  claudepr-71048ad2, historical) also showed every loaded source firing,
  with its P2 pairs 2 ms and 7 ms apart. The prior 2.1.331 run (2026-11-24,
  claudepr-f0321ea0, historical) also showed every loaded source firing,
  with its P2 pairs 2 ms apart. The prior 2.1.330 run (2026-11-22,
  claudepr-10667744, historical) also showed every loaded source firing,
  with its P2 pairs 2 ms apart. The prior 2.1.327 run (2026-11-18,
  claudepr-8d4eb55f, historical) also showed every loaded source firing,
  with its P2 pairs 2 ms apart. The prior 2.1.326 run (2026-11-17,
  claudepr-cc906f52, historical) also showed every loaded source firing,
  with its P2 pairs 2 ms apart. The prior 2.1.325 run (2026-11-14,
  claudepr-9b168e53, historical) also showed every loaded source firing,
  with its P2 pairs 2 ms apart. The prior 2.1.323 run (2026-11-13,
  claudepr-cda1493c, historical) also showed every loaded source firing,
  with its P2 pairs 2–3 ms apart. The dedicated
  sleeping-hook arm observed concurrent starts and
  start-order flips directly. The 2.1.282 run of the same pairs had P2's SessionStart
  pair relay-first, and the same-day 2.1.281 run fired standard-source-first
  throughout; the two prior pins (both historical) split the same way — one
  relay-first on P6's SessionStart, the next project-first —
  which order materializes is run-dependent, not a property of
  the source or the version. The dedicated sleeping-hook probe (project
  hook sleeping 300 ms and logging start/end; relay hook sleeping 0 ms —
  `scripts/probe-stop-edge-contracts.sh` Arm S) supplies the direct
  concurrency proof a timestamp pair alone cannot. Re-measured against the
  pinned 2.1.358 on 2026-12-25 (claudepr-984ed2d5; 6 runs × 2 event pairs
  in one invocation): the two hooks ran **concurrently in 12 of 12
  pairs** — the relay always started while the project hook's sleep was
  still running (project wall time exceeded 300 ms across the firings, so
  the sleep demonstrably executed), and
  the relay **started before** the project hook in **9 of 12 pairs**. The
  prior 2.1.357 run (2026-12-23, claudepr-d4e65167, historical) also showed
  concurrent starts, with relay first in five of twelve pairs. The
  prior 2.1.356 run (2026-12-22, claudepr-5d5e2437, historical) also showed
  concurrent starts, with relay first in seven of twelve pairs. The
  prior 2.1.355 run (2026-12-22, claudepr-8d178217, historical) also showed
  concurrent starts, with relay first in nine of twelve pairs. The
  prior 2.1.354 run (2026-12-21, claudepr-e9db9e79, historical) also showed
  concurrent starts, with relay first in five of twelve pairs. The
  prior 2.1.353 run (2026-12-18, claudepr-c74aafcd, historical) also showed
  concurrent starts, with relay first in seven of twelve pairs. The
  prior 2.1.352 run (2026-12-17, claudepr-fc64e305, historical) also showed
  concurrent starts, with relay first in six of twelve pairs. The
  prior 2.1.351 run (2026-12-16, claudepr-270ad45c, historical) also showed
  concurrent starts, with relay first in eight of twelve pairs. The
  prior 2.1.350 run (2026-12-16, claudepr-1e2725b6, historical) also showed
  concurrent starts, with relay first in six of twelve pairs. The
  prior 2.1.349 run (2026-12-16, claudepr-5a50527f, historical) also showed
  concurrent starts, with relay first in eight of twelve pairs. The
  prior 2.1.348 run (2026-12-15, claudepr-760fe42c, historical) also showed
  concurrent starts, with relay first in eight of twelve pairs. The
  prior 2.1.347 run (2026-12-15, claudepr-9cc40047, historical) also showed
  concurrent starts, with relay first in three of twelve pairs. The
  prior 2.1.346 run (2026-12-12, claudepr-aac5f728, historical) also showed
  concurrent starts, with relay first in seven of twelve pairs. The
  prior 2.1.345 run (2026-12-11, claudepr-c93c0909, historical) also showed
  concurrent starts, with relay first in seven of twelve pairs. The
  prior 2.1.337 run (2026-12-05, claudepr-335d2f43, historical) also showed
  concurrent starts, with relay first in five of twelve pairs. The
  prior 2.1.336 run (2026-12-04, claudepr-42591332, historical) also showed
  concurrent starts, with relay first in two of twelve pairs. The
  prior 2.1.335 run (2026-12-03, claudepr-a28dd9c5, historical) also showed
  concurrent starts, with relay first in four of twelve pairs. The
  prior 2.1.333 run (2026-12-01, claudepr-014e1af6, historical) also showed
  concurrent starts, with relay first in eight of twelve pairs. The
  prior 2.1.332 run (2026-11-25, claudepr-71048ad2, historical) also showed
  concurrent starts, with relay first in four of twelve pairs. The
  prior 2.1.331 run (2026-11-24, claudepr-f0321ea0, historical) also showed
  concurrent starts, with relay first in four of twelve pairs. The
  prior 2.1.330 run (2026-11-22, claudepr-10667744, historical) also showed
  concurrent starts, with relay first in three of twelve pairs. The
  prior 2.1.327 run (2026-11-18, claudepr-8d4eb55f, historical) also showed
  concurrent starts, with relay first in four of twelve pairs. The
  prior 2.1.326 run (2026-11-17, claudepr-cc906f52, historical) also showed
  concurrent starts, with relay first in three of twelve pairs. The
  prior 2.1.325 run (2026-11-14, claudepr-9b168e53, historical) also showed
  concurrent starts, with relay first in one of twelve pairs. The
  prior 2.1.323 run (2026-11-13, claudepr-cda1493c, historical) also showed
  concurrent starts, with relay first in eight of twelve pairs. The
  prior 2.1.322 run (2026-11-11, claudepr-43ffc2a9, historical) also showed
  concurrent starts, with relay first in five of twelve pairs. The
  prior 2.1.321 run (2026-11-10, claudepr-62b4de20, historical) also
  showed concurrent starts, with relay first in five of twelve pairs. The
  prior pin 2.1.319 (claudepr-66b09fde, 2026-11-06, historical: concurrent
  in 12 of 12, relay-first in 4 of 12), the prior pin 2.1.318
  (claudepr-6d273894, 2026-11-04, historical: concurrent
  in 12 of 12, relay-first in 6 of 12), the prior pin 2.1.317
  (claudepr-cd744f39, 2026-11-03, historical: concurrent
  in 12 of 12, relay-first in 4 of 12), the prior pin 2.1.316
  (claudepr-a628ef36, 2026-11-01, historical: concurrent
  in 12 of 12, relay-first in 4 of 12), the prior pin 2.1.312
  (claudepr-069683c7, 2026-10-28, historical: concurrent
  in 24 of 24, relay-first in 12 of 24), the prior pin 2.1.311
  (claudepr-88e4ceed, 2026-10-27, historical: concurrent
  in 12 of 12, relay-first in 1 of 12), the prior pin 2.1.309
  (claudepr-ab96e84a, 2026-10-24, historical), the 2.1.308 run of 2026-10-23
  (claudepr-2f73a845, historical — its re-pin never landed), the prior pin
  2.1.307 (claudepr-f664c5cd, 2026-10-22, historical),
  the one before it (claudepr-9bdddad9, 2026-10-19, historical) and the
  pinned 2.1.282
  run of 2026-09-25 (claudepr-d9553d38) with its two extra same-day
  invocations had measured the same shape — concurrent 24/24 and 12 of 12 each, flips
  8/12, 4/12, 4/12, 3/12, 4/12, 3/12, 1/12, 8/12, 5/12, 1/12, 4/24, 3/12, 6/12, 4/12, 5/12 and 6/12 — and an earlier drift-window invocation had measured
  12 of 12 concurrent with 7 of 12 flips, so the flip rate itself is unstable.
  That reproduces the original 2.1.270 finding
  (concurrent firing observed; start-order flip in 1 of 4 runs) on a later
  version. The guaranteed
  property is only that **all loaded sources fire**.
- OQ-1's read-race clause, resolved as "cannot be ordered away": the relay may
  deliver the payload while user Stop hooks are still starting or running, so
  claude-print *can* observe the Stop before a slow user hook finishes. That
  is acceptable here: the two consumers are independent (claude-print reads
  the payload + transcript and tears down; user hooks post-process
  separately), the single-prompt session shape means no later turn depends on
  hook output, and the pre-existing teardown bounds (graceful child exit
  window, then SIGTERM/SIGKILL; `--stop-hook-timeout` watchdog) are unchanged.
  Do not add logic that assumes the relay fires last.

## OQ-2 / PO-2 — `--setting-sources` suppression: CONFIRMED (primary spelling works)

- P3: `claude -p --setting-sources= --settings <relay>` — **zero** firings from
  the project source (SessionStart and Stop both suppressed; cumulative counts
  unchanged), while the `--settings` relay hooks **still fired** (SessionStart
  and Stop each +1). The empty spelling is accepted, suppresses all standard
  sources, and does **not** suppress the `--settings` file — exactly the
  semantics `--no-inherit-hooks` mode requires. PO-2's fallbacks are moot.
- P4: `--setting-sources=user` selects the user source (sandbox user
  SessionStart fired once; project source absent).
- P5: `--setting-sources=none` — **rejected**, exit 1, before any session
  starts and with zero hook firings: `Error processing --setting-sources:
  Invalid setting source: none. Valid options are: user, project, local`.
The PO-2 fallback spelling is rejected identically by every measured
version (2.1.270 through 2.1.358); do not adopt it.
  (Side observation: `--allowedTools` consumes a variadic value list — pass it
  as `--allowedTools=Bash` or it will swallow a following positional prompt.)

## Hook-timeout enforcement — an overrun relay hook is killed; the session proceeds

`docs/notes/hook-design.md` §Relay Hook configures both relay hooks with
`"timeout": 10` and states Claude Code "does not wait beyond the 10s timeout"
— a claim the merge/suppression/Stop pins above did not cover. Measured
directly against the pinned 2.1.358 on 2026-12-25 (claudepr-984ed2d5; Arm T
of `scripts/probe-stop-edge-contracts.sh`, added 2026-09-26,
claudepr-352cf1df, re-run natively here in the same pinned session as the
rest of the re-pin — the contract's first measurement, against the pinned
2.1.282, had needed the versions-dir PATH shim because the host had already
drifted to 2.1.283 — §Reproducing): the relay-position hook (a `--settings`
file, run with `--setting-sources=` so it is the only loaded hook —
claude-print's isolation-mode shape) was configured with a per-hook
`"timeout": 5` while its script slept 30 s, wired on SessionStart and Stop,
across 4 real single-turn runs (one invocation):

| Signal | Result (2.1.358, 2026-12-25) |
|---|---|
| Hook killed before its sleep finished — `end` line never logged after `start` | **8/8** event firings (4 SessionStart + 4 Stop) |
| Session proceeds — claude exit code | **4/4** runs exit 0 |
| Session proceeds — reply rendered | 4/4 runs (`reply-contains-OK` 4/4) |
| claude process exit − Stop hook start | **5.1 s** in each of 4 runs (4/4) — the configured 5 s timeout, not the 30 s sleep |

The prior 2.1.350 run (2026-12-16, claudepr-1e2725b6, historical — one
invocation, eight of eight firings killed, four of four sessions exit 0 with
replies at 5.1 s), the prior 2.1.349 run (2026-12-16, claudepr-5a50527f, historical — one
invocation, eight of eight firings killed, four of four sessions exit 0 with
replies at 5.1 s), the prior 2.1.348 run (2026-12-15, claudepr-760fe42c,
historical — one invocation, eight of eight firings killed, four of four
sessions exit 0 with replies at 5.1 s, 5.2 s in one run), the prior 2.1.347 run (2026-12-15, claudepr-9cc40047, historical — one
invocation, eight of eight firings killed, four of four sessions exit 0 with
replies at 5.1 s), the prior 2.1.345 run (2026-12-11, claudepr-c93c0909, historical — one
invocation, eight of eight firings killed, four of four sessions exit 0 with
replies at 5.1 s), the prior 2.1.337 run (2026-12-05, claudepr-335d2f43, historical — one
invocation, eight of eight firings killed, four of four sessions exit 0 with
replies at 5.1 s), the prior 2.1.333 run (2026-12-01, claudepr-014e1af6, historical — one
invocation, eight of eight firings killed, four of four sessions exit 0 with
replies at 5.1 s), the prior 2.1.332 run (2026-11-25, claudepr-71048ad2, historical — one
invocation, eight of eight firings killed, four of four sessions exit 0 with
replies at 5.1 s), the prior 2.1.331 run (2026-11-24, claudepr-f0321ea0, historical — one
invocation, eight of eight firings killed, four of four sessions exit 0 with
replies at 5.1 s), the prior 2.1.330 run (2026-11-22, claudepr-10667744, historical — one
invocation, eight of eight firings killed, four of four sessions exit 0 with
replies at 5.1 s), the prior 2.1.327 run (2026-11-18, claudepr-8d4eb55f,
historical — one invocation, eight of eight firings killed, four of four
sessions exit 0 with replies at 5.1 s), the prior 2.1.323 run (2026-11-13, claudepr-cda1493c, historical — one
invocation, eight of eight firings killed, four of four sessions exit 0 with
replies at 5.1 s), the prior 2.1.318 run (2026-11-04, claudepr-6d273894, historical — one
invocation, eight of eight firings killed, four of four sessions exit 0 with
replies at 5.1 s), the prior 2.1.317 run (2026-11-03, claudepr-cd744f39, historical — one
invocation, eight of eight firings killed, four of four sessions exit 0 with
replies at 5.1 s), the prior 2.1.316 run (2026-11-01, claudepr-a628ef36,
historical — one invocation, eight of eight firings killed, four of four
sessions exit 0 with replies at 5.1 s), the prior 2.1.312 run (2026-10-28, claudepr-069683c7,
historical — two
invocations, sixteen of sixteen firings killed, eight of eight sessions exit
0 with replies at 5.1 s), the prior 2.1.309 run (2026-10-24, claudepr-ab96e84a, historical), the
2.1.308 run of 2026-10-23 (claudepr-2f73a845, historical), the
2.1.307 run (2026-10-22, claudepr-f664c5cd, historical), the
2.1.302 run (2026-10-17, claudepr-fa11b4f7, historical) and the
2.1.301 run (2026-10-16, claudepr-7b323468, historical) had each produced the
identical shape — 8 of 8 firings killed, 4 of 4 sessions exit 0 with replies
rendered, and the process exiting at 5.1 s after the Stop hook start in every
run. The prior 2.1.326 run (2026-11-17, claudepr-cc906f52, historical — one
invocation, eight of eight firings killed, four of four sessions exit 0 with
replies at 5.1 s), the prior 2.1.325 run (2026-11-14, claudepr-9b168e53, historical — one
invocation, eight of eight firings killed, four of four sessions exit 0 with
replies at 5.1 s), the earlier 2.1.282 shim measurement (two invocations, 8 runs) had also
produced the identical shape — 16 of 16 firings killed, 8 of 8 sessions exit
0 with replies rendered, `reply-contains-OK` 4 of 4 per invocation, and the
process exiting at the configured 5.0 s after the Stop hook start in every
run — so the enforcement has held unchanged across every version move
measured.

Conclusions:

- The per-hook `timeout` field is **enforced by kill**, not advisory: a hook
  that outlives it never completes (in every firing the hook's post-sleep log
  write never happened).
- The session is **not blocked beyond the timeout**: `-p` runs exit 0 with
  the reply rendered, and the claude process exits ≈ the configured timeout
  after the Stop hook starts. Claude Code waits *up to* the timeout, then
  kills and moves on — exactly the clause the relay design relies on when it
  bounds `hook.sh`/`identity.sh` at 10 s. Enforcement was measured at 5 s; it
  is enforcement *of the field* `src/hook.rs` sets to 10 on both relay hooks,
  so the relay value is the same mechanism at a different setting.
- claude-print's own relay hooks exit in milliseconds (`cat > target ||
  true`); this contract bounds the pathological case — a relay hook that
  hangs — at the configured timeout per hook event rather than an unbounded
  stall, alongside the `--stop-hook-timeout` watchdog that bounds the
  session as a whole.

## Stop firing contract — single-turn baseline

Every completed single-turn `claude -p` run (P1, P2, P3, P4, P6: no tool use)
fired **exactly one Stop per loaded source** (e.g. 2.1.358 P6: user and
relay Stop hooks each fired once, with the project source also loaded (its
firings sit outside the probe's `user|relay-settings` log filter); P3:
relay Stop only). No run produced
zero Stops; no run produced more than one Stop per source — re-verified
unchanged on 2.1.281, 2.1.282, 2.1.287, 2.1.288, 2.1.289, 2.1.290, 2.1.292,
2.1.296, 2.1.300, 2.1.301, 2.1.302, 2.1.303, 2.1.307, 2.1.308, 2.1.309, 2.1.311, 2.1.312, 2.1.316, 2.1.317, 2.1.318, 2.1.321, 2.1.322, 2.1.323, 2.1.325, 2.1.326, 2.1.327, 2.1.330, 2.1.331, 2.1.332, 2.1.333, 2.1.336, 2.1.337, 2.1.345, 2.1.346, 2.1.347, 2.1.348, 2.1.349, and 2.1.350 (historical), whose fixtures pin the count at 1 per loaded source; the active 2.1.357 fixture carries the current measurement.

## Stop firing contract — multi-round tool use, TUI turns, cutoffs

The first-round probes (T1/T2 in `probe-claude-contracts.sh`) ran without an
explicit tool allowlist. On older versions, Bash calls in that shape were
permission-denied; 2.1.270 produced one **extra** Stop firing (2 for one
prompt; one of the two degraded runs in that historical sample, kept as the
hazard note below). On the prior pin, the missing
allowlist alone did not deny Bash, so those counts do not establish the
degraded-path contract. The completed-turn contract was measured with tools
actually permitted
(`scripts/probe-stop-toolallowed.sh`, `scripts/probe-tui-second-turn.sh`);
counts and timings below are the 2.1.358 run — the active pin. Arm D now
installs a command-specific Bash deny rule and verifies an errored Bash result
in each transcript. Its 2.1.358 re-measurement verified 5 of 5 denied-scenario
runs — every run exited 0, verified an errored Bash result, and fired exactly
one Stop. No completed run fired
≠1 Stop. See the hazard note
below the table. Measured scenarios:

| Scenario | Stop firings | Evidence |
|---|---|---|
| Single-turn `claude -p`, no tools | 1 per loaded source | P1–P6 (above) |
| `claude -p`, two sequential permitted Bash rounds (`--allowedTools=Bash`) | **1**, at the turn's true end | one firing, `last_assistant_message` beginning `DONE`, `stop_hook_active: false`, single session id |
| `claude -p`, tool calls permission-denied (degraded, explicit Bash deny) | **1** | Arm D (2.1.358, 2026-12-25): 5/5 denied-scenario runs verified an errored Bash result, every run exited 0, and every run fired exactly one Stop (`stop_hook_active: false`); the historical 2.1.270 hazard — one extra Stop in 1 of 2 runs — did not reproduce (the 2.1.356 run, historical, verified 5 of 5 across one invocation; the 2.1.355 run, historical, verified 5 of 5 across one invocation; the 2.1.354 run, historical, verified 5 of 5 across one invocation; the 2.1.353 run, historical, verified 5 of 5 across one invocation; the 2.1.352 run, historical, verified 5 of 5 across one invocation; the 2.1.350 run, historical, verified 5 of 5 across one invocation; the 2.1.349 run, historical, verified 5 of 5 across one invocation; the 2.1.348 run, historical, verified 5 of 5 across one invocation; the 2.1.347 run, historical, verified 5 of 5 across one invocation; the 2.1.345 run, historical, verified 5 of 5 across one invocation; the 2.1.337 run, historical, verified 5 of 5 across one invocation; the 2.1.336 run, historical, verified 5 of 5 across one invocation; the 2.1.333 run, historical, verified 5 of 5 across one invocation; the 2.1.332 run, historical, verified 5 of 5 across one invocation; the 2.1.331 run, historical, verified 5 of 5 across one invocation; the 2.1.330 run, historical, verified 5 of 5 across one invocation; the 2.1.326 run, historical, verified 5 of 5 across one invocation; the 2.1.325 run, historical, verified 5 of 5 across one invocation; the 2.1.323 run, historical, verified 5 of 5 across one invocation; the 2.1.312 run, historical, verified 6 of 10 across two invocations; the 2.1.311 run, historical, verified 5 of 5 across one invocation; the 2.1.309 run, historical, verified 5 of 10 across two invocations; the 2.1.307 run, historical, verified 10 of 15 across three invocations; the 2.1.308 run, historical, verified 8 of 10 across two) |
| TUI, turn 1 (plain reply) | **1** | firing + reply both observed (1.8 s) |
| TUI, turn 2 in the same session (plain reply) | **1** | firing + reply both observed (1.2 s); TUI status line showed `(running Stop hook)` |
| `claude -p` cut off by `--max-turns 2` mid-task | **0** | exit code 1, zero firings across the run |

*(Timings in the table above are the 2.1.358 measurement. Full 2.1.358
evidence: Arm P — `--allowedTools=Bash` completed both sequential Bash commands, final message beginning `DONE`, exit 0, and one Stop fired,
`stop_hook_active: false`, single session id; T1 — completed (exit 0) with
exactly one firing of its own (the probe's per-arm print is the shared log's
  cumulative project count); TUI turns — 1 Stop each, 1.8 s / 1.2 s
(probe-tui-second-turn, verdict "once-per-turn confirmed", both replies
rendered); cutoff
(T3) — 0 own firings, exit 1. The same-day 2.1.281 run (measured hours before
the host auto-updated mid-re-pin) recorded the same contracts (Arm T clean
at 48.0 s / 60.0 s; probe-tui-second-turn 13.0 s / 9.1 s), and the original
re-run that straddle forced, against 2.1.282, matched them (Arm P clean;
TUI turns — 1 Stop each, 62.5 s / 32.5 s (probe-1 T2, per loaded source),
60.5 s (Arm T multi-round); probe-tui-second-turn
41.6 s / 3.3 s), and the original 2.1.270 run (claudepr-6ef2541c) had
measured 22.6 s / 15.1 s for the plain TUI turns — per-version numbers
live in the fixtures. The 2.1.308 run of 2026-10-23 (claudepr-2f73a845,
historical — measured before its re-pin could land) had TUI turns — 1 Stop
each, 10.1 s / 6.7 s (probe-tui-second-turn), 48.5 s (allowed-tool TUI arm,
its second prompt), and the original 2.1.307 run (claudepr-f664c5cd,
2026-10-22, historical) had measured 9.4 s / 2.8 s for its plain TUI turns —
per-version numbers live in the fixtures. The prior 2.1.309 pin
(claudepr-ab96e84a, 2026-10-24, historical) had TUI turns — 1 Stop each,
3.6 s / 10.3 s (probe-tui-second-turn, verdict "once-per-turn confirmed",
both replies rendered), 52.5 s / 27.0 s (its allowed-tool TUI arm, both
prompts completed at one Stop each, the first reply a model-declined
attempt — a coverage note), and the original 2.1.270 degraded-run hazard
stayed unreproduced there as well — per-version numbers live in the
fixtures. The prior 2.1.311 pin (claudepr-88e4ceed, 2026-10-27, historical)
had TUI turns — 1 Stop each, 2.2 s / 2.1 s (probe-tui-second-turn), 31.5 s /
26.5 s (its allowed-tool TUI arm, both prompts completed at one Stop each,
the first reply a model-declined attempt — a coverage note), and the original
2.1.270 degraded-run hazard stayed unreproduced there as well — per-version
numbers live in the fixtures. The prior 2.1.312 pin (claudepr-069683c7, 2026-10-28, historical) had
TUI turns — 1 Stop each, 7.8 s / 2.1 s (probe-tui-second-turn), 205.1 s
(its allowed-tool TUI arm hit the zero-firing driver window across both
prompts, zero firings), and the original 2.1.270 degraded-run hazard
stayed unreproduced there as well — per-version numbers live in the
fixtures. The prior 2.1.316 pin (claudepr-a628ef36, 2026-11-01, historical)
had TUI turns — 1 Stop each, 0.6 s / 0.9 s (probe-tui-second-turn, verdict
"once-per-turn confirmed", both replies rendered), 29.5 s / 26.0 s (its
allowed-tool TUI arm, both prompts completed at one Stop each), 33.5 s /
31.0 s (probe-claude-contracts T2, two Stops for two loaded sources on each
completed turn), and the original 2.1.316 run (claudepr-a628ef36) had
measured 0.6 s / 0.9 s for its plain TUI turns — per-version numbers live in
the fixtures. The prior 2.1.317 pin (claudepr-cd744f39, 2026-11-03, historical)
had TUI turns — 1 Stop each, 9.5 s / 2.6 s (probe-tui-second-turn, verdict
"once-per-turn confirmed", both replies rendered), 205.1 s / 41.0 s (its
allowed-tool TUI arm — the first prompt hit the documented zero-firing
driver window, the re-run shape, and the second completed at one Stop),
60.5 s / 36.0 s (probe-claude-contracts T2, two Stops for two loaded sources
on each completed turn), and the original 2.1.317 run (claudepr-cd744f39)
had measured 9.5 s / 2.6 s for its plain TUI turns — per-version numbers
live in the fixtures. The prior 2.1.319 pin (claudepr-66b09fde, 2026-11-06,
historical) had TUI turns — 1 Stop each, 8.9 s / 2.8 s
(probe-tui-second-turn, verdict "once-per-turn confirmed", both replies
rendered), 205.1 s / 205.1 s (its allowed-tool TUI arm hit the zero-firing
driver window), and 44.5 s / 33.0 s (probe-claude-contracts T2), and the original
2.1.319 run (claudepr-66b09fde) had measured 8.9 s / 2.8 s for its
plain TUI turns — per-version numbers live in the fixtures. The prior
2.1.318 pin
(claudepr-6d273894, 2026-11-04,
historical) had TUI turns — 1 Stop each, 2.8 s / 2.1 s (probe-tui-second-turn,
verdict "once-per-turn confirmed", both replies rendered), 46.0 s (its
allowed-tool TUI arm completed its second prompt at one Stop after its first
prompt hit the documented zero-firing driver window), 47.5 s / 33.0 s
(probe-claude-contracts T2, two Stops for two loaded sources on each
completed turn), and the original 2.1.318 run (claudepr-6d273894) had
measured 2.8 s / 2.1 s for its plain TUI turns — per-version numbers live
in the fixtures. The prior 2.1.323 pin
(claudepr-cda1493c, 2026-11-13, historical) had TUI turns — 1 Stop each,
1.5 s / 1.5 s (probe-tui-second-turn, verdict "once-per-turn confirmed",
both replies rendered), 30.1 s / 26.5 s (its allowed-tool TUI arm, both
prompts completed at one Stop each), 35.0 s / 31.0 s (probe-claude-contracts
T2, two Stops for two loaded sources on each completed turn), and the original 2.1.323 run
(claudepr-cda1493c) had measured 1.5 s / 1.5 s for its
plain TUI turns — per-version numbers live in the fixtures. The prior 2.1.322 run (2026-11-11,
claudepr-43ffc2a9, historical) measured Arm T at 5.1 s / 5.1 s,
probe-tui-second-turn at 1.2 s / 3.0 s, the allowed-tool TUI at
43.0 s / 31.0 s, and probe-claude-contracts T2 at 47.5 s / 33.5 s, and the original 2.1.321 run (historical) measured
2.4 s / 1.5 s for plain turns, 39.5 s / 29.0 s for the allowed-tool TUI,
and 42.0 s / 34.0 s for T2 — per-version numbers live in the historical
fixture. The prior 2.1.325 pin (claudepr-9b168e53, 2026-11-14,
historical) measured Arm T at 5.1 s / 5.1 s / 5.1 s / 5.1 s,
probe-tui-second-turn at 9.2 s / 1.9 s, the allowed-tool TUI at
205.1 s / 205.1 s (its zero-firing driver window), and
probe-claude-contracts T2 at 62.0 s / 41.5 s, and the original 2.1.325 run
had measured 9.2 s / 1.9 s for its plain TUI turns — per-version numbers
live in the fixtures. The prior 2.1.326 pin (claudepr-cc906f52, 2026-11-17,
historical) measured Arm T at 5.1 s / 5.1 s / 5.1 s / 5.1 s,
probe-tui-second-turn at 17.7 s / 8.1 s, the allowed-tool TUI at
205.1 s / 205.1 s (its zero-firing driver window), and
probe-claude-contracts T2 at 48.0 s / 33.5 s, and the original 2.1.326 run
had measured 17.7 s / 8.1 s for its plain TUI turns — per-version numbers
live in the fixtures. The prior 2.1.327 pin (claudepr-8d4eb55f, 2026-11-18,
historical) measured Arm T at 5.1 s / 5.1 s / 5.1 s / 5.1 s,
probe-tui-second-turn at 11.1 s / 6.0 s, the allowed-tool TUI at
205.1 s / 205.1 s (its zero-firing driver window), and
probe-claude-contracts T2 at 63.0 s / 39.5 s, and the original 2.1.327 run
had measured 11.1 s / 6.0 s for its plain TUI turns — per-version numbers
live in the fixtures. The prior 2.1.330 pin
(claudepr-10667744, 2026-11-22,
historical) measured Arm T at 5.1 s / 5.1 s / 5.1 s / 5.1 s,
probe-tui-second-turn at 12.1 s / 2.1 s, the allowed-tool TUI at
205.1 s / 205.1 s (its zero-firing driver window), and
probe-claude-contracts T2 at 49.0 s / 32.0 s, and the original 2.1.330 run
had measured 12.1 s / 2.1 s for its plain TUI turns — per-version numbers
live in the fixtures. The prior 2.1.331 pin
(claudepr-f0321ea0, 2026-11-24,
historical) measured Arm T at 5.1 s / 5.1 s / 5.1 s / 5.1 s,
probe-tui-second-turn at 6.9 s / 8.8 s, the allowed-tool TUI at
205.1 s / 205.1 s (its zero-firing driver window), and
probe-claude-contracts T2 at 45.5 s / 32.5 s, and the original 2.1.331 run
had measured 6.9 s / 8.8 s for its plain TUI turns — per-version numbers
live in the fixtures. The prior 2.1.332 pin
(claudepr-71048ad2, 2026-11-25,
historical) measured Arm T at 5.1 s / 5.1 s / 5.1 s / 5.1 s,
probe-tui-second-turn at 6.8 s / 2.1 s, the allowed-tool TUI at
205.1 s / 205.1 s (its zero-firing driver window), and
probe-claude-contracts T2 at 47.0 s / 35.5 s, and the original 2.1.332 run
had measured 6.8 s / 2.1 s for its plain TUI turns — per-version numbers
live in the fixtures. The prior 2.1.333 pin
(claudepr-014e1af6, 2026-12-01,
historical) measured Arm T at 5.1 s / 5.1 s / 5.1 s / 5.1 s,
probe-tui-second-turn at 8.1 s / 2.1 s, the allowed-tool TUI at
205.1 s / 205.1 s (its zero-firing driver window), and
probe-claude-contracts T2 at 43.5 s / 33.0 s, and the original 2.1.333 run
had measured 8.1 s / 2.1 s for its plain TUI turns — per-version numbers
live in the fixtures. The prior 2.1.335 pin (historical) measured Arm T at 5.1 s / 5.1 s / 5.1 s / 5.1 s,
probe-tui-second-turn at 13.0 s / 7.8 s, the allowed-tool TUI at
205.1 s / 205.1 s (its zero-firing driver window), and
probe-claude-contracts T2 at 62.5 s / 39.5 s, and the original 2.1.335 run
had measured 13.0 s / 7.8 s for its plain TUI turns — per-version numbers
live in the historical fixture. The prior 2.1.336 pin (claudepr-42591332,
2026-12-04, historical) measured Arm T at 5.1 s / 5.1 s / 5.1 s / 5.1 s,
probe-tui-second-turn at 0.9 s / 1.0 s, the allowed-tool TUI at 30.5 s /
26.0 s, and probe-claude-contracts T2 at 34.0 s / 31.0 s, and the original
2.1.336 run had measured 0.9 s / 1.0 s for its plain TUI turns —
per-version numbers live in the historical fixture. The prior 2.1.337 pin
(claudepr-335d2f43, 2026-12-05, historical) measured Arm T at
5.1 s / 5.1 s / 5.1 s / 5.1 s, probe-tui-second-turn at 9.9 s / 7.7 s, the
allowed-tool TUI at 205.1 s / 205.1 s (its zero-firing driver window), and
probe-claude-contracts T2 at 57.0 s / 38.5 s, and the original 2.1.337 run
had measured 9.9 s / 7.7 s for its plain TUI turns — per-version numbers
live in the historical fixture. The prior 2.1.345 pin
(claudepr-c93c0909, 2026-12-11, historical) measured Arm T at
5.1 s / 5.1 s / 5.1 s / 5.1 s, probe-tui-second-turn at 0.9 s / 0.9 s, the
allowed-tool TUI at 29.5 s / 26.0 s, and
probe-claude-contracts T2 at 33.5 s / 31.0 s, and the original 2.1.345 run
had measured 0.9 s / 0.9 s for its plain TUI turns — per-version numbers
live in the historical fixture. the original 2.1.346 run had measured 2.2 s /
1.8 s for its plain TUI turns — per-version numbers live in the historical
fixture. Its allowed-tool TUI arm hit the documented zero-firing driver
window on both prompts (205.1 s each, zero firings; historical).
(the original 2.1.347 run (historical) had measured 0.9 s / 0.9 s for its plain
TUI turns, 28.5 s / 26.0 s on its allowed-tool TUI arm, and 33.5 s / 31.0 s on
T2 — per-version numbers live in the historical fixture.)
(the original 2.1.348 run (historical) had measured 0.9 s / 0.9 s for its plain
TUI turns, 30.0 s / 26.0 s on its allowed-tool TUI arm, and 35.5 s / 31.0 s on
T2 — per-version numbers live in the historical fixture.)
(the original 2.1.349 run (historical) had measured 0.9 s / 0.9 s for its plain
TUI turns, 31.0 s / 26.0 s on its allowed-tool TUI arm, and 35.5 s / 31.0 s on
T2 — per-version numbers live in the historical fixture.)
(the original 2.1.350 run (historical) had measured 2.1 s / 2.1 s for its plain
TUI turns — per-version numbers live in the historical fixture.) (the original 2.1.351 run
(historical) had plain TUI turns at 0.9 s / 0.9 s, allowed-tool
TUI turns at 29.5 s / 26.0 s, and T2 at 34.0 s / 31.0 s — per-version
numbers live in the historical fixture.) (the original 2.1.352 run
(historical) had plain TUI turns at 0.9 s / 0.6 s, allowed-tool
TUI turns at 31.0 s / 26.0 s, and T2 at 35.5 s / 31.0 s — per-version
numbers live in the historical fixture.) (the original 2.1.353 run
(historical) had plain TUI turns at 1.5 s / 0.9 s, allowed-tool
TUI turns at 30.0 s / 26.0 s, and T2 at 34.0 s / 31.0 s — per-version
numbers live in the historical fixture.) (the original 2.1.354 run
(historical) had plain TUI turns at 2.5 s / 1.8 s, allowed-tool
TUI turns at 205.1 s / 205.1 s (its zero-firing driver window), and
T2 at 65.5 s / 32.0 s — per-version numbers live in the historical
fixture.) (the original 2.1.355 run
(historical) had plain TUI turns at 1.5 s / 0.9 s, allowed-tool
TUI turns at 28.5 s / 26.0 s, and T2 at 33.5 s / 31.0 s —
per-version numbers live in the historical fixture.) (the original 2.1.356 run
(historical) had plain TUI turns at 1.5 s / 0.9 s, allowed-tool
TUI turns at 29.0 s / 26.0 s, and T2 at 33.5 s / 31.0 s —
per-version numbers live in the historical fixture.) (the original 2.1.357 run
(historical) had plain TUI turns at 1.5 s / 1.5 s, allowed-tool
TUI turns at 29.5 s / 26.0 s, and T2 at 34.0 s / 31.0 s —
per-version numbers live in the historical fixture.) The 2.1.358 allowed-tool TUI arm fired one Stop per turn
(28.5 s / 26.5 s); probe-claude-contracts T2 observed two Stops for two
loaded sources on each completed turn (34.5 s / 31.5 s). The dedicated
probe-tui-second-turn.sh run completed both plain turns (1.8 s / 1.2 s).)*

Conclusions:

- Stop fires **once per completed turn**, not once per API round and not once
  per session: a multi-round tool-using turn ends with exactly one Stop, and a
  second prompt in the same TUI session gets its own Stop.
- For claude-print's one-prompt-per-session shape, the first (and only) Stop
  payload is the terminal signal — the Stop Poller's single-fire design is
  correct, and the plan's conditional fallback ("match on the JSONL `Result`
  event") is both unneeded and unusable: a PTY/TUI transcript contains no
  `type: "result"` event (documented in `src/transcript.rs`).
- A `--max-turns` cutoff fires **no** Stop; the child exits with an error.
  That case belongs to the `--stop-hook-timeout` watchdog, not the poller.
- Known hazard (not reachable in the NEEDLE fleet — `claude-print.yaml` passes
  `--dangerously-skip-permissions`): on headless runs where the model's tool
  calls are permission-denied, an extra Stop firing was observed once (2
  firings for one prompt — a 2.1.270 measurement, historical).
  **Re-measured against the pinned 2.1.358 on 2026-12-25** (claudepr-984ed2d5,
  `scripts/probe-stop-edge-contracts.sh` Arm D): its 5 denied-scenario runs
  all contained an errored Bash result, exited 0, and had
  `stop_hook_active: false` on every firing — **every run fired exactly one
  Stop**; the hazard did not reproduce. The
  prior pin 2.1.357 (claudepr-d4e65167, 2026-12-23,
  historical: 5 of 5 verified across one invocation), the
  prior pin 2.1.356 (claudepr-5d5e2437, 2026-12-22,
  historical: 5 of 5 verified across one invocation), the
  prior pin 2.1.355 (claudepr-8d178217, 2026-12-22,
  historical: 5 of 5 verified across one invocation), the
  prior pin 2.1.354 (claudepr-e9db9e79, 2026-12-21,
  historical: 5 of 5 verified across one invocation), the
  prior pin 2.1.353 (claudepr-c74aafcd, 2026-12-18,
  historical: 5 of 5 verified across one invocation), the
  prior pin 2.1.352 (claudepr-fc64e305, 2026-12-17,
  historical: 5 of 5 verified across one invocation), the
  prior pin 2.1.350 (claudepr-1e2725b6, 2026-12-16,
  historical: 5 of 5 verified across one invocation), the
  prior pin 2.1.349 (claudepr-5a50527f, 2026-12-16,
  historical: 5 of 5 verified across one invocation), the
  prior pin 2.1.345 (claudepr-c93c0909, 2026-12-11,
  historical: 5 of 5 verified across one invocation), the
  prior pin 2.1.337 (claudepr-335d2f43, 2026-12-05,
  historical: 5 of 5 verified across one invocation), the
  prior pin 2.1.333 (claudepr-014e1af6, 2026-12-01,
  historical: 5 of 5 verified across one invocation), the
  prior pin 2.1.332 (claudepr-71048ad2, 2026-11-25,
  historical: 5 of 5 verified across one invocation), the
  prior pin 2.1.331 (claudepr-f0321ea0, 2026-11-24,
  historical: 5 of 5 verified across one invocation), the
  prior pin 2.1.330 (claudepr-10667744, 2026-11-22,
  historical: 5 of 5 verified across one invocation), the
  prior pin 2.1.327 (claudepr-8d4eb55f, 2026-11-18,
  historical: 5 of 5 verified across one invocation), the
  prior pin 2.1.326 (claudepr-cc906f52, 2026-11-17,
  historical: 5 of 5 verified across one invocation), the
  prior pin 2.1.325 (claudepr-9b168e53, 2026-11-14,
  historical: 5 of 5 verified across one invocation), the
  prior pin 2.1.323 (claudepr-cda1493c, 2026-11-13,
  historical: 5 of 5 verified across one invocation), the
  prior pin 2.1.318 (claudepr-6d273894, 2026-11-04,
  historical: 5 of 5 verified across one invocation), the
  prior pin 2.1.317 (claudepr-cd744f39, 2026-11-03,
  historical: 5 of 5 verified across one invocation), the
  prior pin 2.1.316 (claudepr-a628ef36, 2026-11-01,
  historical: 5 of 5 verified across one invocation), the
  prior pin 2.1.312 (claudepr-069683c7, 2026-10-28,
  historical: 6 of 10 verified across two invocations), the prior pin 2.1.311
  (claudepr-88e4ceed, 2026-10-27,
  historical: 7 of 10 verified across two invocations), the prior pin
  2.1.309 (claudepr-ab96e84a, 2026-10-24,
  historical: 5 of 10 verified across two invocations), the one before it
  2.1.307 (claudepr-f664c5cd, 2026-10-22,
  historical: 10 of 15 verified across three invocations), the 2.1.308 run
  (claudepr-2f73a845, 2026-10-23, historical: 8 of 10 verified across two
  invocations), the one before those
  (claudepr-9bdddad9, 2026-10-19,
  historical: five of five verified) and the one before that (claudepr-fa11b4f7,
  2026-10-17, historical)
  had measured the same shape, and the pinned 2.1.282 run of 2026-09-25
  (claudepr-d9553d38) had measured it on 15 of 15 completed denied runs
  across three invocations. It stays on record as
  historical: the mechanism was never explained, the reproducing sample was
  two runs, and the single-fire poller's tolerance
  (first payload → transcript retry/fallback path; the watchdog still bounds
  the session) is kept as cheap insurance. Re-measure (Arm D) if
  permission-denied paths ever become a supported mode.

(first filled in by the claudepr-6ef2541c probe run against 2.1.270; the
counts and timings above are re-cited from the 2.1.358 re-measurement — see
plan.md §Stop Poller for the concluded contract)

## Reproducing

```bash
bash scripts/probe-claude-contracts.sh        # merge/suppression/single-turn Stop
bash scripts/probe-stop-toolallowed.sh        # multi-round Stop contract (print mode)
bash scripts/probe-tui-second-turn.sh         # TUI once-per-turn contract
bash scripts/probe-stop-edge-contracts.sh     # sleeping-hook concurrency + degraded-path Stop counts + hook-timeout enforcement
```

Each run is self-contained (sandboxed HOME, scrubbed `CLAUDECODE*` env, forced
`CLAUDE_CODE_ENTRYPOINT=cli` + `CLAUDE_CODE_FORCE_SESSION_PERSISTENCE=1`,
mirroring `src/pty.rs`'s child-environment contract) and prints its version
stamp. Since 2026-09-26 every run is also **version-guarded**
(§Version guard): the measured binary is resolved and pinned at start, and
the run exits non-zero if its version changed by the end — a straddled run's
evidence is invalid and must be re-measured, never cherry-picked from.
Runtime ≈ 1–6 minutes each (model turns via the configured provider;
the Arm T default adds 4 more turns to `probe-stop-edge-contracts.sh`).
`tests/claude_contracts.rs` pins the fixture and re-verifies the cheap
contracts live under `cargo test --test claude_contracts -- --ignored`.

During a drift window (the host auto-updater has repointed `~/.local/bin/
claude` past the **Measured against:** stamp, but the re-pin hasn't landed),
run the probes against the *pinned* version rather than polluting the pin
with the newer binary's numbers: old versions persist under
`~/.local/share/claude/versions/`, so put a symlink named `claude` on PATH
ahead of it —

```bash
mkdir -p /tmp/claude-pin-<v> && ln -sf ~/.local/share/claude/versions/<v> /tmp/claude-pin-<v>/claude
PATH="/tmp/claude-pin-<v>:$PATH" bash scripts/probe-stop-edge-contracts.sh
```

— and let the probe's own version stamp identify what was measured (the
Arm T evidence above was gathered this way, against 2.1.282 while the host
binary had drifted to 2.1.283).

Two probe-authoring notes for whoever reruns these: `--allowedTools` takes a
variadic value list, so pass `--allowedTools=Bash` (equals form) or it will
swallow a following positional prompt; and a hook log of the form
`timestamp|payload` must be counted with a payload-substring filter, not a
field-count check (a filter written for the 4-field `ts|tag|event|payload`
layout silently counts zero on the 2-field layout, which invalidated one TUI
driver run before this was caught).

## Version guard — a mid-run auto-update cannot straddle a measurement

The 2026-09-24 double run (§Re-measurement history) was benign only because
the straddle was noticed. The dangerous shape is the one that is not: an
auto-update landing mid-run mixes measurements from two Claude versions into
one probe session, and a re-pin built on it would stamp one version while
individual evidence numbers came from another — the **Measured against:**
stamp and the active fixtures would "agree" (satisfying the one-pin invariant
claudepr-b590e46d enforces) while being false. Detection after the fact
cannot catch that, so since 2026-09-26 (claudepr-9fe76ef4) every
`probe-*.sh` refuses to produce mixable evidence in the first place.
`scripts/probe-version-guard.sh` owns the mechanism, with two layered
defenses:

- **Pin.** `probe_version_guard_begin` resolves `CLAUDE_BIN` to its final
  symlink target once (`~/.local/bin/claude` is a symlink the auto-updater
  repoints; the versions it leaves behind persist under
  `~/.local/share/claude/versions/`). Every claude invocation in the run then
  execs that one concrete binary, so a mid-run repoint cannot redirect a
  measurement — the 2026-09-24 shape cannot occur at all.
- **Bracket.** `probe_version_guard_end` — the last line of every probe —
  re-runs `--version` on the pinned binary after the measurements and
  compares. This catches the remaining straddle shape, the resolved path
  changing content in place (an install swapping files under a stable path),
  and any mismatch aborts the run as failed: exit 1, the verdict line
  `version-guard: verdict=STRADDLED start=<a> end=<b>`, and an ERROR naming
  the evidence untrustworthy. A missing or unparsable version fails closed
  with exit 2 instead. A stable run ends by stamping the machine-readable
  line the re-pin records beside the fixture write (§Re-pin):

  ```text
  version-guard: verdict=single-version start=<v> end=<v> binary=<path>
  ```

  If the *host* launcher moved on while the run stayed pinned, a final
  `version-guard: note=host-claude-moved-on path-now=<v>` line says so: the
  run's evidence is still single-version (every measurement used the pinned
  binary), but the operator re-pins knowingly — that is the 2026-09-24 shape
  made visible instead of silent.

`scripts/contract-maintenance-gate.sh` brackets itself the same way
(claudepr-9fe76ef4): it captures the live version before detection,
re-captures before writing its status, and a mid-gate update voids the
verdict — `version-stability: straddled (start=… end=…)` in
contract-status.txt, exit 2 (INDETERMINATE, fail closed), with the re-run as
the next step. A probe that straddled under `--run-probes` records it itself
(non-zero `probe-exit` in `probes/<script>.txt`), and its evidence must be
discarded with the gate's.

**Pinning a whole re-pin session.** The per-run pin above protects each
script on its own; to hold one binary across an entire re-pin session — all
four probes plus the stream-json golden capture, so the doc stamp, both
fixture families, and every probe provably name one version — pin it
yourself before starting. Use the drift-window shim from §Reproducing when
the session includes the golden capture (claude-print resolves `claude`
through PATH, so only a PATH pin reaches it):

```bash
mkdir -p /tmp/claude-pin-<v> && ln -sf ~/.local/share/claude/versions/<v> /tmp/claude-pin-<v>/claude
export PATH="/tmp/claude-pin-<v>:$PATH"
```

For the four guarded probes alone, pointing their override at the concrete
binary is equivalent (the guard resolves it to the same pinned file):

```bash
export CLAUDE_BIN="$HOME/.local/share/claude/versions/<v>"
```

Every guarded script in the session then stamps that binary and its verdict
lines, and a host auto-update mid-session cannot reach any of them. The
guard's contract — pin resolution, the bracket's verdict lines and exit
codes, the launcher-repoint immunity, the gate's own bracket, and the
fixture's `version_guard` record — is pinned by `tests/probe_version_guard.rs`.

## Maintenance: re-running after a Claude Code update

The evidence above is pinned to one claude version and carries to a new one
only by re-measurement. The maintenance step has four parts: detect, re-run,
re-pin, and (only if a contract moved) file follow-ups. This section is the
definition of that step, and since 2026-09-24 it has an executable owner:
`scripts/contract-maintenance-gate.sh` performs all four parts (detect →
re-run → evidence → follow-up) and is invoked by CI on every push — see
**Wiring** below — while its detection step additionally runs on a daily
dev-host timer independent of pushes (**Scheduled watch** below). Before
that, the doc-level instruction "re-run them after
any Claude Code update" was unowned and unscheduled.

**Detect.** `bash scripts/check-claude-version-bump.sh` compares the live
`claude --version` against the **Measured against:** stamp at the top of this
file: exit 0 = current, exit 1 = drift (re-run due), exit 2 = cannot
determine. It runs `claude --version` only — no sandbox, no model turns — so
it is safe to run on a schedule or from CI, where exit 1 is the R-2 signal —
and, since claudepr-3094ab2e, a **build-failing gate** (see **Wiring**).
It also checks the active references for both version-pinned fixture classes,
`tests/fixtures/claude_contracts_v*.json` and
`tests/fixtures/stream_json_golden_v*`'s
`.{input,expected,errors}.jsonl` family; historical fixture files that are no
longer selected by a contract test do not hold the gate back. And it rejects
divergent active pins outright (claudepr-b590e46d): the doc stamp and both
active families must agree with each other before anything is compared
against the installed binary — a half-landed re-pin fails the gate (exit 2)
even where claude is absent, and `tests/contract_maintenance.rs`'s
`active_fixture_families_share_one_pinned_version` pins the same invariant
into every `cargo test` run. Since claudepr-893bfc4e the detector also
enforces the one-pin invariant on this document's prose: every version
cited on the **Measured against:** line, in a markdown table row, or in an
`Evidence (…)` preamble must be the active pin or carry the word
`historical` on the same line (the explicit attribution superseded numbers
keep) — anything else is mixed-version evidence and exits 2 before `claude`
is consulted, so the fixtures-move/prose-lags shape of an incomplete re-pin
(the reverted claudepr-2e8c3884) fails the gate mechanically instead of
surviving to review; `tests/contract_maintenance.rs`'s
`doc_evidence_prose_upholds_the_one_pin_invariant` pins the prose check
into every `cargo test` run the same way. A version bump therefore stays
red until the runtime evidence and the stream-json goldens are re-measured
and their active references are re-pinned together.
Versions move in two ways; either should trigger the check:

- the dev host auto-updates the native install
  (`~/.local/share/claude/versions/`, repointing `~/.local/bin/claude`) —
  a manual upgrade lands the same way;
- CI records the version it saw into `last-claude-version.txt` via
  `test_claude_version_recorded` (`tests/version_compat.rs`), and the release
  WorkflowTemplate uploads it as a release asset — diffing consecutive
  artifacts is the fleet-visible drift signal (claudepr-777d3056). The test
  and the gate resolve the artifact dir the same way —
  `$CLAUDE_PRINT_VERSION_ARTIFACT_DIR` when set, else the `cargo metadata`
  `target_directory` (the checkout's `target/` under stock cargo, the fleet
  wrapper's redirect under the wrapper), else the stock `target/` — so the
  two writers always land on one file however the host lays out build output.
  The gate refreshes the same file on every run, in the same full-line format
  `test_claude_version_recorded` writes, so the release asset stays real and
  consistently formatted even when cargo did not run first.

**Wiring.** The `claude-print-ci` WorkflowTemplate (this repo's
`claude-print-ci-workflowtemplate.yml`; the live copy is applied through
`declarative-config`) runs the gate on every push, in verify-only and release
mode alike: it installs the claude binary first (native installer —
`claude --version` needs no auth) so detection compares the *installed*
version instead of recording `unknown`, then invokes
`scripts/contract-maintenance-gate.sh --file-follow-up`. On drift the gate
re-anchors the last-claude-version artifact (same resolution as above), files or updates a GitHub
follow-up issue (idempotent per installed version — searched by a
`claude-contract-drift live=<version>` marker before create), and leaves the
evidence bundle under `target/contract-maintenance/` (`detection.txt`,
`live-contract-tests.txt`, `probes/*.txt`, `contract-status.txt`,
`next-steps.txt`; `live-contract-tests.txt` exists only when the tests
actually ran). The `contract-status.txt` `alert:` line — `none`,
`re-run-due`, or `indeterminate` — mirrors the gate's exit code, so a
release-notes stamp can explain a non-zero gate on its own; the release
path stamps `contract-status.txt` into the
release notes and uploads the refreshed version file as the release asset.
Drift exits the gate non-zero and, since claudepr-3094ab2e, that **fails the
build**: the gate runs as the workflow's FIRST quality gate (before fmt), and
its exit is fatal — exit 1 (drift) or 2 (cannot determine; fails closed)
both go red. A Claude version change therefore *requires* rerunning the
probes, recording updated evidence, and completing the re-pin (or, if a
contract moved, the follow-up beads plus the code/doc changes they demand)
before CI passes again; the re-pin commit itself is what turns the gate
green. This is clearable even though the full probes need model-turn auth CI
does not have, because the probes and the re-pin run host-side (authed dev
host) — CI only enforces that the pinned evidence covers the version it
sees. The follow-up issue survives the red (the gate files it before
exiting), so the hand-off channel is unchanged. Note that CI installs the
*latest* stable claude while the dev host auto-updates on its own schedule —
the two can drift independently, and each is a valid drift signal against
the same pinned stamp. The `tests/contract_maintenance.rs` suite pins this
wiring (the push trigger that submits the template — the Sensor's
push/`refs/heads/main` filters and its `workflowTemplateRef` hand-off, fed
by the vendored EventSource stanza's push subscription — template fragments
including the fatal wrapper, the execution pin of that wrapper
(claudepr-3f4aefad): the invocation must sit on an *uncommented* line
inside the `if ! … exit 1 … fi` — a commented-out gate, an `exit 0`
failure branch, or a `|| true` neuter fails the suite, as does a gate
demoted below any quality gate or the verify-only green exit, a dropped
claude install, or a lost `set -ex` — gate exit-code contract against a
stubbed claude, and the doc/plan mentions) so the automation cannot
silently detach from this page again. When that enforcement goes red on a
version bump, the way through is the procedure below — the §Re-run and
§Re-pin steps (or §File follow-ups when a contract moved) — never
commenting the gate out of the template.

**Scheduled watch.** CI fires only on a push, and Claude Code auto-updates
on its own schedule — the 2026-09-24 re-pin was itself superseded hours
later by the host auto-updater (a 2.1.281 pin, 2.1.282 installed the same
day) with nothing pushed in between. Between pushes, then, the
**Measured against:** stamp and the active fixture pins can be stale with
nothing red. Since 2026-09-25 (claudepr-e6e54313) the detection step
therefore also runs on a schedule independent of repo activity:
`claude-print-contract-drift-watch.timer`, a systemd user timer on the dev
host (`OnCalendar=daily`, `Persistent=true`, so a missed window fires after
the next boot), runs `scripts/contract-drift-watch.sh` — the
credential-free detector and nothing heavier. On drift (detector exit 1)
the watcher files exactly one bead in this repo's bead workspace via
`bead create --unique-ref claude-contract-drift:live-<version>` (the CLI's
atomic idempotent create: daily repeats while the drift persists return
`EXISTING <id>` instead of duplicating), carrying the same
`claude-contract-drift live=<version>` marker as the gate's gh issue — the
hand-off lands in the same queue the re-pin work is dispatched from. Exit 2
(cannot determine) files nothing and fails the unit loudly. Install or
refresh it (after editing the watcher) with
`./scripts/install-contract-drift-watch.sh`: the watcher goes to
`~/.local/libexec/claude-print/`, the units to `~/.config/systemd/user/`,
and the service pins `CLAUDE_PRINT_CONTRACT_REPO=%h/claude-print` — the
shared checkout whose pins the detector reads and whose `.beads/` the
follow-up lands in (the detector itself always runs from that checkout, so
detection logic never goes stale; only the watcher is installed). Result
line: `~/.local/state/claude-print/contract-drift-watch/last-result`
(PASS/DRIFT/INDETERMINATE, the billing-canary state shape); logs:
`journalctl --user -u claude-print-contract-drift-watch.service`.
**Event trigger (primary).** Since claudepr-863104e4 the watch is
event-driven: `claude-print-contract-drift-watch.path` (`PathChanged=` on
`~/.local/bin/claude`, the installer's symlink flip, and on
`~/.local/share/claude/versions`) starts the same idempotent service the
moment a version lands, replacing up to ~24h of detection lag (2.1.347: ~12h).
The service sleeps 20s first (`ExecStartPre`) because a trigger arriving while
the oneshot is already running is absorbed, so the run must see the finished
flip. The daily `.timer` stays as the backstop (missed events, reboots, layout
changes). Proof without a real update: `touch -h ~/.local/bin/claude`.
`tests/contract_drift_watch.rs` and `tests/install_contract_drift_watch.rs`
pin the watcher's exit/filing contract and the installer, so the schedule
cannot silently detach from this page either. The operator-facing sequence
for this timer and the billing canary — prerequisites, installation,
status/log inspection, restart/disable, removal, and failure behavior — is
`docs/notes/scheduled-services-runbook.md`.

**Re-run.** No drift → nothing to do. The cheap live tests re-verify the
merge and suppression contracts against the installed binary in ~35 s
(`cargo test --test claude_contracts -- --ignored`) and are the fastest way
to confirm "no drift within a version" (last verified 2026-09-25 against
2.1.282: 2/2 passed; previously 2026-09-24 against 2.1.282 and 2026-09-14
against 2.1.270: 2/2 passed each). On
drift, run all four scripts from §Reproducing —
each is self-contained (sandboxed mktemp `HOME`, scrubbed `CLAUDECODE*` env,
trust pre-seeded for the probe cwd only, auth by inherited environment) and
stamps the version it measured. Budget 1–6 min each (`probe-stop-edge-contracts.sh`
runs 15 model turns across its three arms — budget up to ~20 min). Note that
`probe-tui-second-turn.sh` can legitimately fail to produce a second
completed reply (an incomplete turn firing no Stop *is* the contract) — an
incomplete second turn is a re-run, not a contract finding; only
"reply rendered + no Stop" would be. Likewise an Arm D run that exits 1 with
zero Stops was cut off by `--max-turns` (the measured cutoff contract) — a
re-run, not a finding; only "completed run (exit 0) with ≠1 Stop per loaded
source" would be. And an Arm T run that exits non-zero or logs no firing for
an event (model-turn failure, `timeout` wrapper) is a re-run — the findings
are "hook `end` logged past its timeout" (timeout not enforced) or "session
blocked or failed after the kill" (enforcement is not clean). And every probe
run ends with its version-guard verdict (§Version guard): `single-version`,
or a run aborted as STRADDLED (exit 1) — a straddled run is itself a re-run;
discard its evidence entirely and do not cherry-pick from it.

**Re-pin** (all contracts unchanged): re-stamp **Measured against:** at the
top of this file; copy `tests/fixtures/claude_contracts_v<old>.json` to
`claude_contracts_v<new>.json`, updating `claude_version`/`measured_at`, and
record the guard verdict beside the write in the fixture's `version_guard`
object — `start`/`end` taken from the probes'
`version-guard: verdict=single-version` lines, all four probes agreeing with
`start == end == claude_version` (the shape is enforced always-on by
`tests/probe_version_guard.rs`; the 2.1.282 pin carries a `retroactive`
provenance note instead, having been measured under the 2026-09-24
full-re-run discipline before the guard existed); then
repoint `FIXTURE` in `tests/claude_contracts.rs` together with its header
comment and any version-citing assertion messages, and update this
document's evidence citations — every version cited in the **Measured
against:** stamp, an evidence-table row, or an `Evidence (…)` preamble must
name the new pin or carry the `historical` marker, or the detector's prose
one-pin check (claudepr-893bfc4e) fails the re-pin commit itself. Commit
doc + fixture + same version. Re-measure the stream-json capture path —
**in the same pinned
session as the probes** (§Version guard, "pinning a whole re-pin session",
so the goldens provably come from the same single version) — and regenerate the
complete `tests/fixtures/stream_json_golden_v<new>.{input,expected,errors}.jsonl`
family, then update all three `include_str!` references, the header comment,
and the stamped `GOLDEN_CLAUDE_VERSION` in `tests/stream_json_contract.rs`.
Do not hand-edit golden bytes or merely rename their files. Commit the doc,
both active fixture families, and their test references in one change so the
always-on suites and this document keep claiming the same version — that
commit is also what turns the CI drift gate green again
(§Wiring above; it is how the 2.1.270 → 2.1.282 re-pin of 2026-09-24 was
landed, via a 2.1.281 pin the host's auto-updater superseded the same day).
Since claudepr-9fe76ef4 the gate additionally brackets itself against a
mid-run update (§Version guard): `version-stability: straddled` in
contract-status.txt means the verdict was voided and the gate exited 2
(fail closed) even where detection alone had said CURRENT — re-run it.

**File follow-ups** (a contract moved): one bead per moved contract,
naming the downstream design that depends on it, and update this document and
the fixture to the new measured truth in the same change, citing sanitized
evidence only (timestamps, counts, tags — never payloads):

| Moved contract | Design that depends on it |
|---|---|
| `--settings` merge (PO-1/OQ-1) | relay wiring in `hook-design.md`; plan hook sections |
| cross-source firing order becoming contractual (OQ-1) | `hook-design.md` read-race note (currently: not contractual, do not order away) |
| `--setting-sources=` suppression (PO-2/OQ-2) | `--no-inherit-hooks` mode (plan) |
| once-per-turn Stop | Stop Poller single-fire design (plan §Stop Poller) |
| `--max-turns` cutoff fires no Stop | watchdog ownership of cutoff cases (plan) |
| per-hook `timeout` no longer enforced (overrun hook not killed, or the session blocked past the kill) | relay `"timeout": 10` bound in `hook-design.md` §Relay Hook; `--stop-hook-timeout` watchdog interaction |
