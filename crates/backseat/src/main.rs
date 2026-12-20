//! BackSeat: lets an agent test a desktop app on a hidden Windows desktop through MCP tools.
//! `backseat serve` speaks MCP over standard input and output. `backseat shot <command line> <out.png>` is a one-off check.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use backseat_core::{Session, Shot, NOTE};
use base64::Engine;
use rmcp::{
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::*,
    schemars, tool, tool_handler, tool_router, ErrorData as McpError, ServerHandler, ServiceExt,
};
use serde::Deserialize;

#[derive(Clone)]
struct BackSeat {
    sessions: Arc<Mutex<HashMap<String, Arc<Session>>>>,
    #[allow(dead_code)]
    tool_router: ToolRouter<Self>,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct RunArgs {
    #[schemars(description = "the script: {\"name\": \"...\", \"steps\": [{\"action\": \"launch\", \"command\": \"...\"}, {\"action\": \"screenshot\"}, {\"action\": \"click\", \"name\": \"...\"}, {\"action\": \"type\", \"name\": \"...\", \"text\": \"...\"}, {\"action\": \"expect_text\", \"contains\": \"...\"}, {\"action\": \"ui_tree\"}, {\"action\": \"wait\", \"ms\": 500}]}")]
    script: serde_json::Value,
    #[schemars(description = "folder for the report; default is backseat-reports in the current directory")]
    out: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct SessionOnly {
    #[schemars(description = "session id returned by start")]
    session: String,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct LaunchArgs {
    session: String,
    #[schemars(description = "full command line of the app to start on the hidden desktop")]
    command: String,
    #[schemars(description = "opt in to a loopback browser debugging port for a WebView2 app; off by default, closed on stop")]
    debug_port: Option<bool>,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct WindowArgs {
    session: String,
    #[schemars(description = "window index or part of its title; default is the first titled window")]
    window: Option<String>,
    #[schemars(description = "screenshot only: return the image even when the client area is one flat colour")]
    force: Option<bool>,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct ClickArgs {
    session: String,
    window: Option<String>,
    #[schemars(description = "name of the control as shown by ui_tree")]
    name: Option<String>,
    #[schemars(description = "CSS selector for web content; only with the debug_port opt-in")]
    css: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct TypeArgs {
    session: String,
    window: Option<String>,
    #[schemars(description = "name of the control as shown by ui_tree")]
    name: String,
    text: String,
}

fn ok(text: String) -> Result<CallToolResult, McpError> {
    Ok(CallToolResult::success(vec![ContentBlock::text(format!("{text}\n{NOTE}"))]))
}

fn err(text: String) -> Result<CallToolResult, McpError> {
    Ok(CallToolResult::error(vec![ContentBlock::text(format!("{text}\n{NOTE}"))]))
}

impl BackSeat {
    fn new() -> Self {
        Self { sessions: Arc::new(Mutex::new(HashMap::new())), tool_router: Self::tool_router() }
    }

    fn get(&self, id: &str) -> Result<Arc<Session>, String> {
        self.sessions.lock().unwrap().get(id).cloned().ok_or_else(|| format!("no session '{id}'"))
    }
}

#[tool_router]
impl BackSeat {
    #[tool(description = "Create a hidden desktop session. Returns the session id. Nothing is shown to the user and the real mouse and keyboard are not used.")]
    async fn start(&self) -> Result<CallToolResult, McpError> {
        match Session::start() {
            Ok(s) => {
                let id = s.id.clone();
                self.sessions.lock().unwrap().insert(id.clone(), Arc::new(s));
                ok(format!("session {id}"))
            }
            Err(e) => err(e),
        }
    }

    #[tool(description = "Start an app on the session's hidden desktop and list its windows.")]
    async fn launch(&self, Parameters(a): Parameters<LaunchArgs>) -> Result<CallToolResult, McpError> {
        let s = match self.get(&a.session) { Ok(s) => s, Err(e) => return err(e) };
        match s.launch(a.command, a.debug_port.unwrap_or(false)) {
            Ok(m) => {
                let w = s.windows().unwrap_or_default();
                let list: Vec<String> = w.iter().map(|w| format!("[{}] '{}' {}x{} pid {}", w.index, w.title, w.width, w.height, w.pid)).collect();
                ok(format!("{m}\nwindows:\n{}", list.join("\n")))
            }
            Err(e) => err(e),
        }
    }

    #[tool(description = "Capture a window with PrintWindow and return a PNG. A client area of one flat colour (empty window, WPF or GPU-rendered app) is reported as not capturable unless force is set.")]
    async fn screenshot(&self, Parameters(a): Parameters<WindowArgs>) -> Result<CallToolResult, McpError> {
        let s = match self.get(&a.session) { Ok(s) => s, Err(e) => return err(e) };
        match s.screenshot(a.window, a.force.unwrap_or(false)) {
            Ok(Shot::Png(bytes, w, h)) => {
                let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
                Ok(CallToolResult::success(vec![ContentBlock::image(b64, "image/png"), ContentBlock::text(format!("{w}x{h}\n{NOTE}"))]))
            }
            Ok(Shot::Blank(w, h)) => {
                err(format!("not capturable: the {w}x{h} window's client area is one flat colour. Either the window is empty or the app is WPF or GPU-rendered, which PrintWindow cannot capture."))
            }
            Ok(Shot::Gpu(w, h, mods)) => err(format!("not capturable: the {w}x{h} window belongs to a process that loads {mods} and most of its client area is one colour, so its content is probably GPU-drawn and missing from PrintWindow. Set force to get the image anyway.")),
            Err(e) => err(e),
        }
    }

    #[tool(description = "Outline of the window's UI Automation tree: control type, name and automation id. WebView2 page content does not appear here.")]
    async fn ui_tree(&self, Parameters(a): Parameters<WindowArgs>) -> Result<CallToolResult, McpError> {
        let s = match self.get(&a.session) { Ok(s) => s, Err(e) => return err(e) };
        match s.ui_tree(a.window) { Ok(t) => ok(t), Err(e) => err(e) }
    }

    #[tool(description = "Click a control by name through UI Automation (invoke, toggle or select). With the debug_port opt-in, css clicks an element in web content. Never moves the real pointer.")]
    async fn click(&self, Parameters(a): Parameters<ClickArgs>) -> Result<CallToolResult, McpError> {
        let s = match self.get(&a.session) { Ok(s) => s, Err(e) => return err(e) };
        match s.click(a.window, a.name, a.css) { Ok(t) => ok(t), Err(e) => err(e) }
    }

    #[tool(description = "Put text into a control by name. Uses the UI Automation value pattern; falls back to window messages and says so. Never uses the real keyboard.")]
    async fn type_text(&self, Parameters(a): Parameters<TypeArgs>) -> Result<CallToolResult, McpError> {
        let s = match self.get(&a.session) { Ok(s) => s, Err(e) => return err(e) };
        match s.type_text(a.window, a.name, a.text) { Ok(t) => ok(t), Err(e) => err(e) }
    }

    #[tool(description = "Run a whole script on a fresh hidden desktop and write a report folder (report.json, report.md, one PNG per screenshot step). Returns the summary and the report path. Always cleans up.")]
    async fn run(&self, Parameters(a): Parameters<RunArgs>) -> Result<CallToolResult, McpError> {
        let script: backseat_core::run::Script = match serde_json::from_value(a.script) { Ok(s) => s, Err(e) => return err(format!("bad script: {e}")) };
        let out = std::path::PathBuf::from(a.out.unwrap_or_else(|| "backseat-reports".into()));
        match backseat_core::run::run(script, &out) {
            Ok(r) => {
                let md = std::fs::read_to_string(r.dir.join("report.md")).unwrap_or_default();
                let text = format!("report folder: {}\n{md}", r.dir.display());
                if r.passed { ok(text) } else { err(text) }
            }
            Err(e) => err(e),
        }
    }

    #[tool(description = "Read-only check of what this PC supports: Windows version and edition, hidden desktop mode, Windows Sandbox, WebView2 runtime, capturable app types, and how to enable Windows Sandbox. Changes nothing.")]
    async fn doctor(&self) -> Result<CallToolResult, McpError> {
        ok(backseat_core::doctor::run().text)
    }

    #[tool(description = "End the session: stops the app and its child processes and closes the hidden desktop.")]
    async fn stop(&self, Parameters(a): Parameters<SessionOnly>) -> Result<CallToolResult, McpError> {
        let removed = self.sessions.lock().unwrap().remove(&a.session);
        match removed {
            Some(arc) => match Arc::try_unwrap(arc) {
                Ok(s) => ok(s.stop()),
                Err(_) => err("session is busy".into()),
            },
            None => err(format!("no session '{}'", a.session)),
        }
    }
}

#[tool_handler]
impl ServerHandler for BackSeat {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build()).with_server_info(Implementation::new("backseat", env!("CARGO_PKG_VERSION")))
    }
}

fn shot_cli(command: &str, out: &str) -> Result<(), String> {
    let s = Session::start()?;
    let r = (|| {
        println!("{}", s.launch(command.to_string(), false)?);
        match s.screenshot(None, false)? {
            Shot::Png(b, w, h) => { std::fs::write(out, b).map_err(|e| e.to_string())?; println!("saved {w}x{h} to {out}"); }
            Shot::Blank(w, h) => println!("not capturable: {w}x{h} client area is one flat colour"),
            Shot::Gpu(w, h, m) => println!("not capturable: {w}x{h} window, process loads {m}"),
        }
        Ok::<(), String>(())
    })();
    println!("{}", s.stop());
    println!("{NOTE}");
    r
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("serve") => {
            let server = BackSeat::new();
            let sessions = server.sessions.clone();
            let running = server.serve(rmcp::transport::stdio()).await?;
            running.waiting().await?;
            // Client went away: end every session still open so no app or desktop is left behind.
            let all: Vec<Arc<Session>> = sessions.lock().unwrap().drain().map(|(_, s)| s).collect();
            for s in all { if let Ok(s) = Arc::try_unwrap(s) { s.stop(); } }
            Ok(())
        }
        Some("doctor") => {
            let d = backseat_core::doctor::run();
            if args.iter().any(|a| a == "--json") { println!("{}", serde_json::to_string_pretty(&d.json)?); } else { print!("{}", d.text); }
            Ok(())
        }
        Some("run") if args.len() >= 2 => {
            let text = std::fs::read_to_string(&args[1]).map_err(|e| format!("cannot read script: {e}"))?;
            let script: backseat_core::run::Script = serde_json::from_str(&text).map_err(|e| format!("bad script: {e}"))?;
            let out = args.iter().position(|a| a == "--out").and_then(|i| args.get(i + 1)).cloned().unwrap_or_else(|| "backseat-reports".into());
            let r = backseat_core::run::run(script, std::path::Path::new(&out))?;
            println!("{}", std::fs::read_to_string(r.dir.join("report.md")).unwrap_or_default());
            println!("report folder: {}", r.dir.display());
            std::process::exit(if r.passed { 0 } else { 1 });
        }
        Some("shot") if args.len() == 3 => shot_cli(&args[1], &args[2]).map_err(|e| e.into()),
        _ => {
            eprintln!("usage:\n  backseat serve                       MCP server on standard input and output\n  backseat shot <command line> <out.png>   start an app on a hidden desktop, save one screenshot, stop\n  backseat run <script.json> [--out <folder>]   run a script, write a report folder (default backseat-reports); exit 1 if a step fails\n  backseat doctor [--json]             what this PC supports (read-only)");
            std::process::exit(2);
        }
    }
}
