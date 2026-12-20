//! Scripted runs: a JSON script in, a report folder (report.json, report.md, PNG per screenshot step) out.
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde::Deserialize;
use serde_json::json;

use crate::{Session, Shot, NOTE};

#[derive(Debug, Deserialize)]
pub struct Script {
    #[serde(default = "default_name")]
    pub name: String,
    pub steps: Vec<Step>,
}

fn default_name() -> String { "run".into() }

#[derive(Debug, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum Step {
    Launch { command: String, #[serde(default)] debug_port: bool },
    Wait { ms: u64 },
    Screenshot { window: Option<String>, #[serde(default)] force: bool, label: Option<String> },
    UiTree { window: Option<String> },
    Click { window: Option<String>, name: Option<String>, css: Option<String> },
    Type { window: Option<String>, name: String, text: String },
    /// Passes when the window's UI tree outline contains the text.
    ExpectText { window: Option<String>, contains: String },
}

pub struct StepResult {
    pub index: usize,
    pub action: &'static str,
    pub status: &'static str, // passed, failed, skipped
    pub detail: String,
    pub image: Option<String>,
    pub ms: u128,
}

pub struct Report {
    pub name: String,
    pub passed: bool,
    pub dir: PathBuf,
    pub steps: Vec<StepResult>,
    pub cleanup: String,
}

fn safe(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    if s.is_empty() { "run".into() } else { s }
}

fn action_name(s: &Step) -> &'static str {
    match s {
        Step::Launch { .. } => "launch", Step::Wait { .. } => "wait", Step::Screenshot { .. } => "screenshot", Step::UiTree { .. } => "ui_tree",
        Step::Click { .. } => "click", Step::Type { .. } => "type", Step::ExpectText { .. } => "expect_text",
    }
}

/// Run the script on a fresh hidden desktop, write the report under `out_root`, always stop the session.
pub fn run(script: Script, out_root: &Path) -> Result<Report, String> {
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let dir = out_root.join(format!("{}-{}", safe(&script.name), stamp));
    std::fs::create_dir_all(&dir).map_err(|e| format!("cannot create report folder: {e}"))?;
    let session = Session::start()?;
    let mut results: Vec<StepResult> = Vec::new();
    let mut failed = false;
    for (i, step) in script.steps.iter().enumerate() {
        let action = action_name(step);
        if failed {
            results.push(StepResult { index: i, action, status: "skipped", detail: "an earlier step failed".into(), image: None, ms: 0 });
            continue;
        }
        let t0 = Instant::now();
        let mut image = None;
        let r: Result<String, String> = (|| match step {
            Step::Launch { command, debug_port } => session.launch(command.clone(), *debug_port),
            Step::Wait { ms } => { std::thread::sleep(std::time::Duration::from_millis(*ms)); Ok(format!("waited {ms} ms")) }
            Step::Screenshot { window, force, label } => match session.screenshot(window.clone(), *force)? {
                Shot::Png(bytes, w, h) => {
                    let file = format!("{:02}-{}.png", i + 1, safe(label.as_deref().unwrap_or("screenshot")));
                    std::fs::write(dir.join(&file), bytes).map_err(|e| e.to_string())?;
                    image = Some(file.clone());
                    Ok(format!("saved {file} ({w}x{h})"))
                }
                Shot::Blank(w, h) => Err(format!("not capturable: the {w}x{h} client area is one flat colour (empty window, WPF or GPU-rendered app)")),
                Shot::Gpu(w, h, m) => Err(format!("not capturable: the {w}x{h} window's process loads {m}; its content is probably GPU-drawn")),
            },
            Step::UiTree { window } => session.ui_tree(window.clone()),
            Step::Click { window, name, css } => session.click(window.clone(), name.clone(), css.clone()),
            Step::Type { window, name, text } => session.type_text(window.clone(), name.clone(), text.clone()),
            Step::ExpectText { window, contains } => {
                let tree = session.ui_tree(window.clone())?;
                if tree.contains(contains.as_str()) { Ok(format!("found '{contains}'")) } else { Err(format!("'{contains}' not found in the UI tree")) }
            }
        })();
        let ms = t0.elapsed().as_millis();
        match r {
            Ok(d) => results.push(StepResult { index: i, action, status: "passed", detail: d, image, ms }),
            Err(e) => { failed = true; results.push(StepResult { index: i, action, status: "failed", detail: e, image, ms }); }
        }
    }
    let cleanup = session.stop();
    let report = Report { name: script.name.clone(), passed: !failed, dir: dir.clone(), steps: results, cleanup };
    write_report(&report)?;
    Ok(report)
}

fn write_report(r: &Report) -> Result<(), String> {
    let steps: Vec<_> = r.steps.iter().map(|s| json!({"step": s.index + 1, "action": s.action, "status": s.status, "detail": s.detail, "image": s.image, "ms": s.ms})).collect();
    let j = json!({"name": r.name, "status": if r.passed { "passed" } else { "failed" }, "isolation_and_limits": NOTE, "cleanup": r.cleanup, "steps": steps});
    std::fs::write(r.dir.join("report.json"), serde_json::to_string_pretty(&j).unwrap()).map_err(|e| e.to_string())?;
    let mut md = format!("# Run report: {}\n\nStatus: **{}**\n\nIsolation and capture limits: {}\n\nCleanup: {}\n\n| Step | Action | Status | Detail |\n|---|---|---|---|\n", r.name, if r.passed { "passed" } else { "failed" }, NOTE, r.cleanup);
    for s in &r.steps {
        let first = s.detail.lines().next().unwrap_or("").replace('|', "/");
        md.push_str(&format!("| {} | {} | {} | {} |\n", s.index + 1, s.action, s.status, first));
    }
    let imgs: Vec<_> = r.steps.iter().filter_map(|s| s.image.as_ref()).collect();
    if !imgs.is_empty() { md.push_str("\n## Screenshots\n\n"); for i in imgs { md.push_str(&format!("- {i}\n")); } }
    std::fs::write(r.dir.join("report.md"), md).map_err(|e| e.to_string())
}
