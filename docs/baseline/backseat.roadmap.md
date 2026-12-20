---
baseline_schema: "3.1.0"
pack: "backseat"
document: "roadmap"
status: "active"
updated: "2026-12-20"
code_ref: "unknown"
---

# BackSeat - Roadmap

## Status

Order changed by the owner on 2026-12-20 (BKS-D9, BKS-D10): hidden desktop mode first, clean Windows mode later.

| Phase | Scope | Depends on | Status |
|---|---|---|---|
| Phase 1 | Spike: hidden desktop capture (sandbox part dropped) | - | closed |
| Phase 2 | Hidden desktop mode: core, MCP server and CLI | Phase 1 | built; real run on the owner PC passed all checks |
| Phase 3 | `run` reports and `doctor` for hidden desktop mode | Phase 2 | built; real run on the owner PC passed all checks |
| Phase 4 | Packaging, Windows 10/11 Home/Pro test matrix for hidden desktop mode | Phase 3 | done locally; other Windows versions unverified |
| Phase 5 | Clean Windows mode: sandbox, inside agent, `wsb` fast path | Phase 4, a PC with Windows Sandbox on | deferred |

## Product promise today

- Hidden desktop mode on this PC: screenshots and clicks for Win32 and WebView2 apps, without touching the owner's mouse or keyboard.
- WPF apps capture only their frame, and GPU-rendered apps capture blank. No working route exists for an unmodified app. Only an app changed to render itself can be captured. Every report and `doctor` say so.
- No file or registry isolation in this mode, and every report says so.
- Clean Windows mode is planned and not verified. It is not promised until it is tested on a PC with Windows Sandbox on.
## Phase 1: Spike

Answer BKS-Q1 (hidden desktop screenshots), BKS-Q2 (sandbox visibility, start time, RAM) and BKS-Q3 (several sandboxes), all in `backseat.hallucination.md`.

- Start Win32, WPF, WebView2 and a GPU-rendered app on a hidden desktop; capture each; drive one button through UI Automation.
- Start Windows Sandbox from a `.wsb` file whose logon command runs a Rust agent; send a command and get a screenshot back through the mapped folder, without the `wsb` command.

Acceptance:
- Capture result recorded per app type (works, black, partial).
- A command sent through the mapped folder returns a screenshot from inside the sandbox; start time and RAM recorded here.

Verification gate: real runs on the owner's PC (Windows 11 Pro 22631), not mocks.

Outcome (2026-12-20): the hidden desktop part ran for real, results in the capture question of the decision log (Win32 and WebView2 capture, WPF partial, GPU apps blank, graphics capture refused off the input desktop). The sandbox part was not run: the owner keeps Windows Sandbox off (see the closed decision on it), so the sandbox acceptance line above is unmet and its questions stay unanswered.

## Phase 2: Hidden desktop mode (core)

Goal: an MCP client and a CLI start an app on a separate desktop, see it through PrintWindow screenshots, read its UI tree, click and type, and stop it cleanly, for Win32 and WebView2 apps.

- Rust workspace with a core library (desktop session, launch, capture, UI Automation) and an MCP server over standard input and output, built on the decisions in BKS-D5.
- MCP tools `start`, `launch`, `screenshot`, `ui_tree`, `click`, `type`, `stop`. `install` is dropped for this mode: there is no clean Windows to install into.
- Capture uses PrintWindow only, never BitBlt (BKS-D10). A capture that comes back blank or frame-only is reported as "not capturable", not returned as a picture.
- Every tool result carries the isolation level ("no file or registry isolation") and the capture limits.
- `stop` ends the app and its child processes and closes the desktop.
- WebView2 content cannot be reached by UI Automation; the route for it is an open decision (BKS-Q4).

Acceptance:
- A scripted MCP client launches the Win32 fixture and the WebView2 fixture on the hidden desktop, gets a correct screenshot of each, reads the Win32 UI tree and clicks its button.
- The WPF and GPU fixtures return "not capturable" with the reason.
- After `stop`, no test process and no hidden desktop remains.
- The owner's pointer position and the foreground window are sampled during the run and do not change.

Verification gate: real runs on the owner's PC, one yes from the owner per run.

Outcome (2026-12-20): a scripted MCP client ran every acceptance line on the owner PC with the test apps; all checks passed, including 531 pointer and foreground samples with no change. Limits found: the not-capturable decision is a heuristic (flat client area, or a GPU runtime loaded plus a mostly flat area), so an empty window or an app that links a graphics runtime can be flagged wrongly (a force option returns the image anyway); 
Follow-up (2026-12-20): a text box and a key-sink test control were added; typing by value setting and by the stated window-message fallback both passed in a real run, and the handshake now reports the product name. Typing into a control that shares its name with a label now picks the one that supports the action.

## Phase 3: Reports and doctor

- `run`: script in, report with screenshots and log out.
- `doctor`: which modes this PC supports, which app types are capturable, how to enable Windows Sandbox for the later mode.

Outcome (2026-12-20): `run` takes a JSON script and writes a report folder (JSON, Markdown, one PNG per screenshot step, no HTML) and stops with exit 1 when a step fails, after cleaning up; `doctor` is read-only. A real run on the owner PC passed a passing script, a failing script (failed step named, later step skipped), a GPU app step failing as not capturable, the same script through the MCP tool, and `doctor` (Windows 11 Pro 22631, hidden desktop supported, Windows Sandbox not available (edition or feature off), WebView2 present), with no test process or desktop left and no pointer or foreground change in 929 samples. Not verifiable on this PC: `doctor` on Home and on Windows 10; those answers follow the documented edition and build rules only.

## Phase 4: Packaging and test matrix

- Self-contained executable for the host.
- Run on Windows 10 22H2, Windows 11 23H2 and 24H2, Home and Pro; record which were run for real and which are unverified.

Outcome (2026-12-20): static-runtime release build with remapped paths made locally, leak scan clean (ASCII, UTF-16, forward slashes), only Windows system libraries imported, full client check passed from a clean folder; the executable was deleted afterwards and nothing was published. Details, the matrix (one real row, the rest unverified) and the dependency licences are in the packaging document of the pack. The project licence stays with the owner.

## Phase 5: Clean Windows mode (deferred)

The clean Windows half of BKS-D1, on the compatibility floor from BKS-D8. Starts only when a PC with Windows Sandbox on is available.

- Spike first: the questions on sandbox window, start time, RAM and several instances (BKS-Q2, BKS-Q3), then `.wsb` generation, the inside agent, the mapped-folder protocol, networking off by default, and the `wsb` fast path.
- Capture of WPF and GPU apps is expected to work here because the sandbox has its own displayed desktop; this is untested.

## Risks

- Hidden desktop mode cannot capture WPF or GPU apps, which is a large share of desktop apps.
- Clean Windows mode has no verification path on the owner PC while the feature is off.
- WebView2 interaction may need the debugging-port route, which opens a local port (BKS-Q4).
- Windows 10 1903 and Home machines may not be available for real tests.

## Next action

- Brand, banner, mark, report figure and README are built from the chosen direction. The repository stays private until the owner decides to publish it.
- Open for later: a landing page (needs an owner go), clean Windows mode (Phase 5, needs a PC with Windows Sandbox on), and the other rows of the test matrix (need other machines). Any future screen needs an approved sketch first (BKS-D7).
