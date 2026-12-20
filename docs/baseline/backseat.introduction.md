---
baseline_schema: "3.1.0"
pack: "backseat"
document: "introduction"
status: "active"
updated: "2026-12-20"
code_ref: "unknown"
---

# BackSeat - Introduction

Name: **BackSeat** (BKS-D6 in `backseat.hallucination.md`).

## Pain points

- An agent testing a desktop app with computer use takes over the owner's mouse, keyboard and screen. On an earlier project, a test drag landed in the owner's chat window and selected text.
- The app under test can dirty the real machine: registry writes, files, changed settings.
- A full virtual machine is heavy to build and run; a cloud desktop costs money and needs internet.

## Problem

No local tool gives an agent a clean Windows or a private desktop, installs a build there, lets the agent click, type and take screenshots, returns a report and cleans up, all while the owner keeps using the same PC.

## Example situation

1. A worker finishes a build and calls the MCP tool `run` with the executable and a test script.
2. BackSeat starts a Windows Sandbox in the background, installs the app, and the small agent inside follows the script and takes a screenshot per step.
3. The worker gets the screenshots and the log; the sandbox is discarded.
4. The owner's pointer never moves.

## Core feature (selling point)

Build order: hidden desktop mode first, clean Windows mode later (BKS-D10).

Both modes, chosen per task (BKS-D1):

1. **Clean Windows mode (Windows Sandbox):** every test starts from a clean Windows and is discarded afterwards.
2. **Hidden desktop mode:** the app runs on a separate, invisible Windows desktop and the agent drives it without the real mouse or keyboard.

Simplest setup the core must work on: Windows 10 1903 Pro for clean Windows mode, any Windows 10 1903+ or Windows 11 edition for hidden desktop mode, one app under test, one MCP client.

## Licence

- AGPL-3.0 (BKS-D11).

## Support

- Windows 10 1903 and later, and Windows 11, every edition including Home (BKS-D2).
- Windows Sandbox exists only on Pro, Enterprise and Education; Home gets hidden desktop mode only, with no file or registry isolation (BKS-D3).
- Any MCP-capable agent (BKS-D4).

## Current truth

- Hidden desktop mode is the first to be built. A spike on the owner PC (Windows 11 Pro) showed it captures Win32 and WebView2 apps; WPF apps capture only their frame, GPU-rendered apps capture blank, and no working route exists for an unmodified app. Only an app changed to render itself can be captured.
- Clean Windows mode is planned for later and is not verified: Windows Sandbox is off on the owner PC by owner choice.
- Only throwaway spike code exists. Everything below is planned.

## Target

### Clean Windows mode

- Compatibility floor, valid on every Windows that has Windows Sandbox: BackSeat writes a `.wsb` file with a mapped folder and a logon command; the logon command starts a small agent inside; the agent takes commands and returns screenshots and logs through the mapped folder.
- Fast path: when the `wsb` command exists (Windows 11 24H2 and later), BackSeat uses `wsb start`, `exec`, `share` and `stop`. The protocol with the inside agent stays the same, so results match across versions.
- Networking inside the sandbox is off by default and on only when a script needs it.

### Hidden desktop mode

- The app starts on a separate Windows desktop the owner cannot see.
- The agent acts through UI Automation, never the real pointer.
- No file or registry isolation; every report states the isolation level used.

### Shared

- MCP tools: `start`, `install`, `launch`, `screenshot`, `ui_tree`, `click`, `type`, `stop`, and `run`, which runs a script and returns a report with screenshots.
- `doctor` command: lists which modes this PC supports, which app types are capturable, and how to enable Windows Sandbox.
- No GUI in the MVP: CLI plus MCP server.

## Constraints

- Not a heavy VM and not a cloud service (owner's brief).
- The inside agent runs on a clean Windows with no runtime installed, so it ships as one self-contained executable.
- Any screen added later (for example an HTML report or a live viewer) needs a sketch the owner approves before code (BKS-D7).
- Public project material names no other product as the source of the idea.
- Brand, README and landing page are the maintainer's work; the owner picks a brand direction from sketches first.
