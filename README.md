<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/banner-dark.svg">
    <img alt="BackSeat. Two panes: behind, your screen with a pointer; in front, the hidden desktop where the agent works, with a button ringed in teal." src="assets/banner-light.svg" width="100%">
  </picture>
</p>

# BackSeat

An agent can test a desktop app on a **separate, hidden Windows desktop** without touching your mouse, keyboard or screen. BackSeat starts the app there, takes screenshots, reads its UI tree, clicks and types through UI Automation, and returns a report. You keep working on the same PC.

It is an [MCP](https://modelcontextprotocol.io) server, so any MCP-capable agent can use it, and a small command line for scripted runs.

> **Status: early.** Hidden desktop mode works and is tested on one PC (Windows 11 Pro, build 22631). Clean Windows mode (a throwaway Windows Sandbox) is planned and not built. See [Limits](#limits).

## Why

Giving an agent computer use on your own desktop means it takes over your pointer and keyboard, and the app under test can dirty your machine. A full virtual machine is heavy, and a cloud desktop costs money and needs a network. BackSeat is the light option: a second desktop on the same machine, driven by UI Automation, never by the real pointer.

## How it works

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/steps-dark.svg">
    <img alt="Five steps: start, launch, see, act, stop." src="assets/steps-light.svg" width="100%">
  </picture>
</p>

1. **Start** a session. BackSeat creates a hidden desktop. It is never switched to, so your input desktop does not change.
2. **Launch** an app on it.
3. **See**: take a screenshot of a window (PrintWindow only) or read its UI tree.
4. **Act**: click a control by name, or put text into one, through UI Automation.
5. **Stop**: the app and all its child processes end and the desktop is closed. When the client disconnects with a session open, the same cleanup runs.

## Report

A scripted run writes a report folder: `report.json`, `report.md` and one PNG per screenshot step. A failed step stops the script, marks the rest skipped and still cleans up.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/report-dark.svg">
    <img alt="A run report with four steps marked passed and a small screenshot of the app with its button." src="assets/report-light.svg" width="560">
  </picture>
</p>

## Get it

**Download.** The [latest release](https://github.com/the-khiem7/BackSeat/releases/latest) has `backseat-v0.1.0-windows-x64.exe` and a `.sha256` file next to it. Check the download before you run it:

```powershell
(Get-FileHash .\backseat-v0.1.0-windows-x64.exe -Algorithm SHA256).Hash.ToLower()
# compare with the hash in backseat-v0.1.0-windows-x64.exe.sha256
```

The executable is a single static file for 64-bit Windows with no installer and no redistributable. It is not code-signed, so Windows may show a warning on first run.

**Or build it.** You need Windows, Rust (stable, MSVC toolchain) and the Visual Studio build tools.

```powershell
cargo build --release -p backseat
```

The result is `target\release\backseat.exe` (about 2.7 MB).

## Use it from an MCP client

Register the executable as a stdio server. The exact file differs per client; the entry looks like this:

```json
{
  "mcpServers": {
    "backseat": {
      "command": "C:\\path\\to\\backseat.exe",
      "args": ["serve"]
    }
  }
}
```

| Tool | What it does |
|---|---|
| `start` | Create a hidden desktop session and return its id. |
| `launch` | Start an app (a full command line) on that desktop and list its windows. Optional `debug_port` for WebView2, see below. |
| `screenshot` | Capture a window as a PNG. A flat or GPU-looking window is reported as not capturable unless `force` is set. |
| `ui_tree` | Outline of a window's UI Automation tree: control type, name, automation id, value. |
| `click` | Click a control by `name` (invoke, toggle or select). With the debug port, `css` clicks an element in web content. |
| `type_text` | Put text into a control by name: the value pattern first, then window messages as a stated fallback. |
| `stop` | End the session and clean up. |
| `run` | Run a whole script (below) and write a report folder. |
| `doctor` | Read-only check of what this PC supports. |

Every result states the isolation level and the capture limits.

## Command line

```powershell
backseat serve                                # MCP server on standard input and output
backseat run script.json [--out <folder>]     # run a script, write a report; exit code 1 if a step fails
backseat doctor [--json]                      # what this PC supports, read-only
backseat shot "<command line>" out.png        # start an app, save one screenshot, stop
```

The report folder defaults to `backseat-reports` in the current directory.

A script is JSON:

```json
{
  "name": "smoke",
  "steps": [
    { "action": "launch", "command": "\"C:\\path\\to\\app.exe\"" },
    { "action": "wait", "ms": 500 },
    { "action": "screenshot", "label": "start" },
    { "action": "click", "name": "Click me" },
    { "action": "expect_text", "contains": "clicked:1" },
    { "action": "type", "name": "Name box", "text": "hello" }
  ]
}
```

Actions: `launch`, `wait`, `screenshot`, `ui_tree`, `click`, `type`, `expect_text` (passes when the window's UI tree contains the text).

## Limits

- **Windows only.** Built for Windows 10 1903 and later and Windows 11, including Home. Tested so far only on **Windows 11 Pro, build 22631**. Other versions and editions are unverified.
- **No isolation.** The app runs as you, on your files and registry. A hidden desktop hides the window and keeps your input untouched; it does not sandbox anything.
- **What can be captured.** Win32 and WebView2 apps capture correctly. WPF apps capture only their frame, and GPU-rendered apps (Direct3D, OpenGL, Vulkan) capture blank. For these BackSeat reports "not capturable" instead of returning an empty picture. The check is a heuristic: an empty window, or an app that merely loads a graphics library, can be flagged wrongly, and `force` returns the image anyway. No working route exists for an unmodified WPF or GPU app. An app changed to render itself can be captured.
- **Screenshots use PrintWindow only.** Copying from the window's device context on a hidden desktop returns pixels of your real screen, so it is never used.
- **WebView2 pages were not found by UI Automation** in tests, so clicking inside a page needs an opt-in route: `launch` with `debug_port` starts the app with a browser debugging port on `127.0.0.1` and a random free port. It is off by default and closed on `stop`. While it is open, any process on the machine can reach that port.
- **Clean Windows mode is not built.** The planned second mode runs the app in a throwaway Windows Sandbox. It needs Windows Pro, Enterprise or Education and is untested. `backseat doctor` says what your PC offers and how to enable the feature.
- **No user interface.** BackSeat is a command line and an MCP server.

## Check your own PC

```powershell
backseat doctor
```

It reports the Windows version and edition, whether hidden desktop mode works, whether Windows Sandbox is available, whether the WebView2 runtime is present, and which app types capture. It changes nothing.

## Develop

| Folder | Contents |
|---|---|
| `crates/backseat-core` | Hidden desktop sessions, capture, UI Automation, scripted runs, `doctor`. |
| `crates/backseat` | The `backseat` executable: MCP server and command line. |
| `crates/mcp-check` | A scripted MCP client that checks a build end to end and samples the pointer and foreground window. |
| `spike/` | Throwaway test apps (Win32, WPF, WebView2, Direct3D) and early experiments. Not part of the product. |
| `docs/baseline/` | Decisions, results and limits recorded while building. |
| `assets/` | The pictures used here. |

To run the end-to-end check, build the test apps (`cargo build` for the native ones, `dotnet build -c Release` in `spike/fixture-wpf` and `spike/fixture-wv2`) and run `mcp-check <backseat.exe> <fixture-native.exe> <fixture-wpf.exe> <fixture-wv2.exe>`.

## Licence

[GNU Affero General Public License v3.0](LICENSE). Every third-party crate in the executable is permissively licensed; the list is in `docs/baseline/backseat.packaging.md`.
