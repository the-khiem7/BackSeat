---
baseline_schema: "3.1.0"
pack: "backseat"
document: "hallucination"
status: "active"
updated: "2026-12-20"
code_ref: "unknown"
---

# BackSeat - Hallucination

## Entry index

| ID | About | Status | Related |
|---|---|---|---|
| BKS-D1 | Core feature: two modes | closed | - |
| BKS-D2 | Supported Windows versions | closed | BKS-D3 |
| BKS-D3 | Home editions: hidden desktop only | closed | BKS-D2 |
| BKS-D4 | Clients: any MCP agent | closed | - |
| BKS-D5 | Tech stack | closed | - |
| BKS-D6 | Name | closed | - |
| BKS-D7 | Sketch approval before UI code | closed | - |
| BKS-D8 | Lesson: do not tie the base to one Windows build | closed | BKS-D2 |
| BKS-D9 | Windows Sandbox stays off on the owner PC; sandbox spike dropped | closed | BKS-Q2, BKS-Q3 |
| BKS-D10 | Build order: hidden desktop first; PrintWindow only | closed | BKS-D1, BKS-D9 |
| BKS-D11 | Project licence: AGPL-3.0 | closed | - |
| BKS-D12 | Brand: two panes mark and banner, report card as second picture | closed | - |
| BKS-Q1 | Screenshots on a hidden desktop | partly answered | BKS-D1 |
| BKS-Q2 | Sandbox window visibility, start time, RAM | not run | BKS-D9 |
| BKS-Q3 | Several sandboxes at once | not run | BKS-D9 |
| BKS-Q4 | WebView2 interaction route | open | BKS-Q1 |

## Closed decisions

### BKS-D1: Core feature: two modes

- Decision: BackSeat has two modes chosen per task: clean Windows (Windows Sandbox, discarded after each run) and hidden desktop (no takeover of the real mouse or keyboard). Decided by the owner, 2026-12-20.
- Why: the owner chose "both, choose the mode per task" [user].
- Rejected: clean Windows as the only core - the owner chose both [user]. Hidden desktop as the only core - the owner chose both [user].

### BKS-D2: Supported Windows versions

- Decision: Support Windows 10 1903 and later and Windows 11, every edition including Home. Decided by the owner, 2026-12-20.
- Why: the owner wants deep Windows 10 and 11 support, not a base tied to one recent build [user]. Windows Sandbox and `.wsb` configuration exist from Windows 10 1903 (build 18342 for `.wsb`) [agent].
- Rejected: Windows 10 22H2 and Windows 11 only - the owner chose 1903+ [user]. Pro and above only - the owner chose every edition [user].

### BKS-D3: Home editions: hidden desktop only

- Decision: On Home editions, which lack Windows Sandbox, BackSeat offers hidden desktop mode only, without a file or registry isolation layer. Decided by the owner, 2026-12-20.
- Why: the owner declined the optional app-level isolation layer [user].
- Rejected: a third-party app-level file and registry isolation layer as an option on Home - the owner declined it [user].

### BKS-D4: Clients: any MCP agent

- Decision: BackSeat is an MCP server usable by any MCP-capable agent. Decided by the owner, 2026-12-20.
- Why: the owner chose every MCP agent over a single agent family [user].
- Rejected: one agent family only - the owner chose every MCP agent [user].

### BKS-D5: Tech stack

- Decision: Rust with `windows-rs`, the `uiautomation` crate and `rmcp`, for both the host and the agent inside the sandbox. Decided by the owner, 2026-12-20.
- Why: the core is UI Automation and low-level Win32; `windows-rs` is Microsoft's binding for both plus screen capture APIs; the inside agent must be one small self-contained executable on a clean Windows [agent].
- Rejected: C# .NET - the owner chose Rust [user]. Go - the owner chose Rust [user].

### BKS-D6: Name

- Decision: The name is `BackSeat`. Decided by the owner, 2026-12-20.
- Why: the owner approved BackSeat [user]; it plays on "backseat driver": the agent drives from the back seat without touching the owner's wheel [agent].
- Rejected: SpareDesk, SandSeat, DeskWise, BoxSeat, StuntDesk, SeatBox, JumpSeat, SpareSeat, AttestBox, QuietBox, GhostSeat, QuietWise, SandWise, StuntSeat and others - the owner chose BackSeat [user].

### BKS-D7: Sketch approval before UI code

- Decision: Any screen with a visual interaction gets a plain-word description, a sketch and measurable acceptance criteria, and the owner approves the sketch before any code. Owner standing rule for all projects; recorded for this pack 2026-12-20.
- Why: text alone drifted between the owner and everyone who built from the text on an earlier project [user].

### BKS-D8: Lesson: do not tie the base to one Windows build

- Decision: Design every Windows feature as a compatibility floor that works on Windows 10 1903+, plus optional fast paths when the machine has more (for example the `wsb` command on 24H2+).
- What happened: the analysis first recommended upgrading to Windows 11 24H2 for the `wsb` command, then proposed 23H2 as the floor. The owner rejected both as too narrow [user].
- Why it looked reasonable: `wsb` makes sandbox control much simpler [agent].

### BKS-D9: Windows Sandbox stays off; sandbox spike dropped

- Decision: Windows Sandbox is not enabled on the owner PC, and the sandbox half of the Phase 1 spike (agent over a mapped folder, window, start time, RAM, several instances) is not run. Decided by the owner, 2026-12-20.
- Why: enabling the feature needs admin and a restart, which closes all agent sessions [user].
- Rejected: enabling the feature for the spike - the owner declined [user].
- Consequence: the clean Windows mode (BKS-D1) has no real run on this PC. Its design stays a plan, and every claim about it is unverified until a PC with the feature on is available.

### BKS-D10: Build order and capture method

- Decision: Hidden desktop mode is built first; clean Windows mode becomes a later phase, tested when a machine with Windows Sandbox is available. The product promise is hidden desktop for Win32 and WebView2 apps on this PC; WPF and GPU apps are stated as not capturable without app changes. Screenshots use PrintWindow only, never BitBlt. Decided by the owner, 2026-12-20.
- Why: the owner declined enabling Windows Sandbox [user]; the spike showed BitBlt on a hidden desktop returns pixels of the real screen [agent].
- Rejected: building clean Windows mode unverified, a different test PC now, and a hidden-desktop-only product claim - the owner chose the order above [user].
- Effect on BKS-D1: both modes stay the goal; only the order and what is promised today change.

### BKS-D11: Project licence

- Decision: BackSeat is released under the GNU Affero General Public License version 3. The `LICENSE` file holds the licence text and each crate declares `AGPL-3.0-only`. Decided by the owner, 2026-12-20.
- Why: the owner chose AGPL-3.0 [user]. Every shipped dependency is permissively licensed, so the combination is allowed [agent].
- Rejected: leaving the licence undecided - the owner chose a licence [user].
- Note: `AGPL-3.0-only` rather than "or later" is the narrower reading of "AGPL-3.0"; the owner can widen it later.

### BKS-D12: Brand direction

- Decision: The brand is the "two panes" direction: your screen as a quiet pane behind, the agent hidden desktop as the pane in front with one teal-ringed control. The run report card is the second picture. Calm neutral palette with a single accent, a plain system sans, light and dark pairs, our own vector drawings. Decided by the owner, 2026-12-20.
- Why: the owner rejected a first round of playful directions and asked for a serious, minimal, premium tone, then picked this direction from three sketches [user].
- Rejected: a theatre backstage look, a quilted seat look and a press-proof look in round one; a single-ring look and a report-only look in round two - the owner chose two panes with the report card [user].
- Rules: pictures state only what the code does; no vendor or product names in the repository or the pack; the sketches stay out of version control.

## Open questions

### BKS-Q1: Screenshots on a hidden desktop

Status: partly answered by real runs on the owner PC (Windows 11 Pro 22631), 2026-12-20, with throwaway test apps that each show one button.

| App type | PrintWindow with full content | UI Automation click |
|---|---|---|
| Win32 (GDI) | works | works |
| WPF | partial: frame only, client area blank | works |
| WebView2 | works | button not found by UI Automation, on the real desktop too, even with renderer accessibility forced on; inconclusive. Clicking through the browser debugging protocol on a loopback port worked on the hidden desktop |
| GPU swapchain (Direct3D 11) | blank, also blank on the real desktop | works |

- Windows Graphics Capture fails on the hidden desktop for all four types (error "could not capture the given window"). On the real desktop it captures WPF and GPU apps correctly.
- BitBlt from the window device context on the hidden desktop returned pixels of the owner real screen. It must never be used.
- The app rendering itself worked on the hidden desktop: a WPF app rendered its own visual to a bitmap and a Direct3D app read its own back buffer, both with the right colours. This needs code inside the app under test, so it is not a general route for an unmodified app.
- Unanswered: a capture route for an unmodified WPF or GPU app on a hidden desktop, and UI Automation on WebView2 content. The debugging-protocol route for WebView2 needs the app started with an extra browser argument and opens a local port any local process can reach.
- Not covered by this test: other WPF or GPU apps may behave differently, and only one PC and one Windows build were tested.

A non-input desktop has no compositor painting, so normal capture returns black; `PrintWindow` with full-content rendering may still fail for GPU or WebView2 apps. Which app types can BackSeat capture in hidden desktop mode?

- Recommendation: test Win32, WPF, WebView2 and a GPU-rendered app first in Phase 1; report unsupported types in `doctor` and in each report.

### BKS-Q2: Sandbox window visibility, start time, RAM

Status: not run, see BKS-D9.

Does the Windows Sandbox window appear on the owner's screen, and how long and how much RAM does a start take on the owner's PC (Windows 11 Pro 23H2, 23 GB RAM)?

- Recommendation: measure in Phase 1; minimise or move the window if it shows.

### BKS-Q3: Several sandboxes at once

Status: not run, see BKS-D9.

Can several Windows Sandbox instances run at once on each supported version?

- Recommendation: test in Phase 1; queue runs when only one is allowed.

### BKS-Q4: WebView2 interaction route

UI Automation does not find web content in the WebView2 fixture on either desktop. Clicking through the browser debugging protocol on a loopback port worked on the hidden desktop, but it needs an extra browser argument at app start and opens a port any local process can reach.

- Recommendation: offer it only as an explicit opt-in per run with a random port, and say so in the report; otherwise WebView2 apps are screenshot-only.
