//! Codex role context and configured restoration through Herdr's native session protocol.

pub mod integration;
pub mod messaging;

use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{agent::CodexOptions, config::Config, files, git, herdr::Herdr};

pub const RUNTIME: &str = ".herdr/codex";
pub const MAX_CONTEXT: usize = 64 * 1024;
const FORMAT: u32 = 1;

pub fn validate_runtime(root: &Path) -> Result<(), String> {
    let runtime = root.join(RUNTIME);
    files::validate(root, &runtime, files::Kind::Directory)?;
    files::validate(root, &runtime.join("lock"), files::Kind::Directory)?;
    for name in ["snapshots", "bindings", "sessions", "claims"] {
        let directory = runtime.join(name);
        files::validate(root, &directory, files::Kind::Directory)?;
        if directory.exists() {
            for entry in fs::read_dir(&directory).map_err(|e| e.to_string())? {
                let entry = entry.map_err(|e| e.to_string())?;
                files::validate(root, &entry.path(), files::Kind::File)?;
            }
        }
    }
    Ok(())
}

pub fn pane_environment() -> Result<Vec<(String, String)>, String> {
    Ok(vec![
        (
            "CODEX_HOME".into(),
            integration::home()?.display().to_string(),
        ),
        ("CODEX_THREAD_ID".into(), String::new()),
        ("CREW_CODEX_BINDING".into(), String::new()),
    ])
}

/// Where a Codex role runs. On the Herdr TUI `socket` is the server's socket; on herdr-core it
/// is `hc:<id>`, the terminal's `crew.core` label (see `hc::Hc::core_id`), the workspace is the
/// crew's space, the tab its `herdr.tab` and the pane and terminal the terminal's address.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Context {
    socket: String,
    workspace: String,
    tab: String,
    pane: String,
    terminal: String,
}

const CORE: &str = "hc:";

impl Context {
    pub fn core(id: &str, space: &str, tab: &str, address: &str) -> Context {
        Context {
            socket: format!("{CORE}{id}"),
            workspace: space.into(),
            tab: tab.into(),
            pane: address.into(),
            terminal: address.into(),
        }
    }

    fn on_core(&self) -> bool {
        self.socket.starts_with(CORE)
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    version: u32,
    token: String,
    root: PathBuf,
    cwd: PathBuf,
    name: String,
    workspace: String,
    prompt: String,
    options: CodexOptions,
    codex_home: PathBuf,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    extra_dirs: Vec<PathBuf>,
    /// Native tree crews need Codex multi_agent_v2 on every launch and resume.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    tree: bool,
}

pub const TREE_FEATURE: &str = "features.multi_agent_v2=true";

/// The `-c` overrides crew adds to every Codex launch and resume (and to the app-server
/// preflight): hooks always, and multi_agent_v2 for native tree crews, whose prompt names the
/// v2 collaboration tools (`followup_task`, `list_agents`). Codex defaults it to off.
pub fn crew_overrides(tree: bool) -> Vec<String> {
    let mut args = vec!["-c".to_string(), "features.hooks=true".to_string()];
    if tree {
        args.extend(["-c".to_string(), TREE_FEATURE.to_string()]);
    }
    args
}

#[derive(Serialize, Deserialize)]
struct Binding {
    context: Context,
    token: String,
    /// Version selected when launching this process, not the potentially upgraded CLI that
    /// a sender finds later. Legacy bindings conservatively keep terminal delivery.
    #[serde(default)]
    codex_version: Option<(u32, u32, u32)>,
}

#[derive(Serialize, Deserialize)]
struct Session {
    id: String,
    context: Context,
}

fn token_valid(token: &str) -> bool {
    token.len() == 32
        && token
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

fn session_valid(id: &str) -> bool {
    !id.is_empty()
        && !id.starts_with('-')
        && id.len() <= 128
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

fn path(root: &Path, directory: &str, key: &str) -> PathBuf {
    root.join(RUNTIME)
        .join(directory)
        .join(format!("{key}.json"))
}

fn read<T: for<'de> Deserialize<'de>>(root: &Path, path: &Path) -> Result<T, String> {
    files::validate(root, path, files::Kind::File)?;
    let file = File::open(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let mut text = String::new();
    file.take(512 * 1024 + 1)
        .read_to_string(&mut text)
        .map_err(|e| e.to_string())?;
    if text.len() > 512 * 1024 {
        return Err("Codex runtime artifact is too large".into());
    }
    serde_json::from_str(&text)
        .map_err(|e| format!("invalid Codex artifact {}: {e}", path.display()))
}

fn write(root: &Path, path: &Path, value: &impl Serialize) -> Result<(), String> {
    files::write(
        root,
        path,
        &serde_json::to_string(value).map_err(|e| e.to_string())?,
    )
}

struct Lock(PathBuf);
impl Lock {
    fn acquire(root: &Path) -> Result<Self, String> {
        let path = root.join(RUNTIME).join("lock");
        files::validate(root, &path, files::Kind::Directory)?;
        let start = Instant::now();
        loop {
            match fs::create_dir(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(e)
                    if e.kind() == std::io::ErrorKind::AlreadyExists
                        && start.elapsed() < Duration::from_secs(3) =>
                {
                    sleep(Duration::from_millis(50))
                }
                Err(e) => {
                    return Err(format!(
                        "Codex runtime lock {}: {e}; if a previous helper crashed, remove its empty lock directory",
                        path.display()
                    ));
                }
            }
        }
    }
}
impl Drop for Lock {
    fn drop(&mut self) {
        let _ = fs::remove_dir(&self.0);
    }
}

/// Two stable hashes produce short filenames; the stored full context is always compared.
fn context_key(context: &Context) -> String {
    let bytes = serde_json::to_vec(context).unwrap();
    format!(
        "{:016x}{:016x}",
        files::fnv64(0xcbf29ce484222325, &bytes),
        files::fnv64(0x84222325cbf29ce4, &bytes)
    )
}

fn new_token() -> Result<String, String> {
    files::random_hex(16).map_err(|e| format!("cannot create Codex binding token: {e}"))
}

fn text(value: &Value, key: &str) -> Result<String, String> {
    value[key]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .ok_or_else(|| format!("Herdr did not return {key}"))
}

fn pane_context(value: &Value, socket: String) -> Result<Context, String> {
    let pane = &value["pane"];
    Ok(Context {
        socket,
        workspace: text(pane, "workspace_id")?,
        tab: text(pane, "tab_id")?,
        pane: text(pane, "pane_id")?,
        terminal: text(pane, "terminal_id")?,
    })
}

pub fn context_prompt(c: &Config, name: &str, rendered: &str) -> Result<String, String> {
    let board = c.effective_board_path();
    let schema = match c.wiki_dir() {
        Some(dir) => dir.join("SCHEMA.md"),
        None => c.root.join(crate::prompt::SCHEMA_FILE),
    };
    let context = format!(
        "{rendered}\nCrew runtime paths: the board is {} and its schema is {}. Only {} writes the board. Paths in the role instructions retain their documented meaning relative to the main checkout {}.\n",
        board.display(),
        schema.display(),
        c.board.writer,
        c.root.display()
    );
    if context.len() > MAX_CONTEXT {
        return Err(format!(
            "Codex role {name}: rendered context is {} bytes; maximum is {MAX_CONTEXT}",
            context.len()
        ));
    }
    Ok(context)
}

/// The Herdr TUI pane a Codex role starts in.
pub fn tui_context(herdr: &Herdr, pane: &str) -> Result<Context, String> {
    let status = herdr
        .call(&["status", "server", "--json"])
        .map_err(|e| e.to_string())?;
    let version = status["version"]
        .as_str()
        .ok_or("Herdr did not return a server version")?;
    if !supported_herdr(version) {
        return Err("Codex crews require Herdr server 0.9.3 or newer".into());
    }
    let result = herdr
        .call(&["pane", "get", pane])
        .map_err(|e| e.to_string())?;
    pane_context(&result, text(&status, "socket")?)
}

/// Writes the role's snapshot and binds it to `context`, where Codex starts next.
pub fn prepare(
    context: Context,
    c: &Config,
    name: &str,
    rendered: &str,
    options: &CodexOptions,
) -> Result<(), String> {
    let role = c.session_role(name).ok_or("unknown role")?;
    let cwd = if role.worktree {
        c.worktree_path(name).ok_or("missing worktree")?
    } else {
        c.root.clone()
    };
    git::verify_checkout(&c.root, &cwd)?;
    let mut options = options.clone();
    options.resolve_dirs(&c.root)?;
    let extra_dirs = options.extra_dirs.clone();
    let snapshot = Snapshot {
        version: FORMAT,
        token: new_token()?,
        root: c.root.clone(),
        cwd,
        name: name.into(),
        workspace: c.label.clone(),
        prompt: context_prompt(c, name, rendered)?,
        options,
        codex_home: integration::home()?,
        extra_dirs,
        tree: c.codex_tree,
    };
    write(
        &c.root,
        &path(&c.root, "snapshots", &snapshot.token),
        &snapshot,
    )?;
    let _lock = Lock::acquire(&c.root)?;
    bind(&snapshot, context)?;
    Ok(())
}

pub fn supported_herdr(value: &str) -> bool {
    let parts: Vec<_> = value.split('.').map(str::parse::<u32>).collect();
    matches!(parts.as_slice(), [Ok(a),Ok(b),Ok(c)] if (*a,*b,*c) >= (0,9,3))
}

fn bind(snapshot: &Snapshot, context: Context) -> Result<(), String> {
    write(
        &snapshot.root,
        &path(&snapshot.root, "bindings", &context_key(&context)),
        &Binding {
            context,
            token: snapshot.token.clone(),
            codex_version: Some(crate::process::detect("codex")?),
        },
    )
}

fn snapshot(root: &Path, token: &str) -> Result<Snapshot, String> {
    if !token_valid(token) {
        return Err("invalid Codex binding token".into());
    }
    let mut snapshot: Snapshot = read(root, &path(root, "snapshots", token))?;
    if snapshot.version != FORMAT
        || snapshot.token != token
        || snapshot.root != root
        || snapshot.prompt.len() > MAX_CONTEXT
        || !crate::config::is_agent_name(&snapshot.name)
        || !snapshot.options.problems().is_empty()
        || !snapshot.codex_home.is_absolute()
        || snapshot.extra_dirs.iter().any(|dir| {
            !dir.is_absolute() || dir.to_str().is_none_or(|s| s.chars().any(char::is_control))
        })
    {
        return Err("Codex snapshot is incompatible with this checkout or crew version".into());
    }
    for dir in snapshot.extra_dirs.clone() {
        snapshot.options.add_extra_dir(dir);
    }
    // Tree snapshots written before `tree` existed still carry the tree runtime prompt.
    snapshot.tree |= snapshot.prompt.contains(crate::prompt::CODEX_TREE_HEADING);
    git::verify_checkout(root, &snapshot.cwd)?;
    Ok(snapshot)
}

#[cfg(unix)]
fn rpc(context: &Context, method: &str, params: Value) -> Result<Value, String> {
    use std::os::unix::net::UnixStream;
    let mut stream =
        UnixStream::connect(&context.socket).map_err(|e| format!("Herdr socket: {e}"))?;
    stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .map_err(|e| e.to_string())?;
    stream
        .set_write_timeout(Some(Duration::from_secs(2)))
        .map_err(|e| e.to_string())?;
    writeln!(
        stream,
        "{}",
        json!({"id":"herdr-crew-codex","method":method,"params":params})
    )
    .map_err(|e| e.to_string())?;
    let mut line = String::new();
    BufReader::new(stream)
        .take(2 * 1024 * 1024)
        .read_line(&mut line)
        .map_err(|e| e.to_string())?;
    let value: Value =
        serde_json::from_str(&line).map_err(|e| format!("invalid Herdr response: {e}"))?;
    if let Some(error) = value.get("error") {
        return Err(format!("{}: {}", error["code"], error["message"]));
    }
    value
        .get("result")
        .cloned()
        .ok_or("Herdr response has no result".into())
}

#[cfg(not(unix))]
fn rpc(_: &Context, _: &str, _: Value) -> Result<Value, String> {
    Err("Codex crews currently require macOS or Linux".into())
}

fn inherited_environment() -> Result<Option<Context>, String> {
    if std::env::var("HERDR_ENV").ok().as_deref() != Some("1") {
        return Ok(None);
    }
    let env = |name| {
        std::env::var(name).map_err(|_| format!("missing {name} in the Codex hook environment"))
    };
    Ok(Some(Context {
        socket: env("HERDR_SOCKET_PATH")?,
        workspace: env("HERDR_WORKSPACE_ID")?,
        tab: env("HERDR_TAB_ID")?,
        pane: env("HERDR_PANE_ID")?,
        terminal: String::new(),
    }))
}

/// The herdr-core terminal this process runs in, from `HC_TERMINAL_ID`; its id, space and tab
/// come from its labels (`live_context`).
fn inherited_core() -> Option<Context> {
    let address = std::env::var("HC_TERMINAL_ID")
        .ok()
        .filter(|a| !a.is_empty())?;
    Some(Context::core("", "", "", &address))
}

/// The places this process may run in: the Herdr TUI pane, then the herdr-core terminal. A
/// core started from a TUI pane passes the pane's variables on, so both may be set; an
/// incomplete TUI environment then only rules the TUI out.
fn inherited_contexts() -> Result<Vec<Context>, String> {
    let core = inherited_core();
    let mut contexts: Vec<Context> = match inherited_environment() {
        Ok(tui) => tui.into_iter().collect(),
        Err(_) if core.is_some() => Vec::new(),
        Err(e) => return Err(e),
    };
    contexts.extend(core);
    Ok(contexts)
}

fn live_context(context: Context) -> Result<Context, String> {
    if context.on_core() {
        let t = crate::hc::Hc::from_env().get(&context.pane)?;
        if t["state"] != "live" {
            return Err(format!("terminal {} is not live", context.pane));
        }
        let label = |key: &str| {
            t["labels"][key]
                .as_str()
                .filter(|v| !v.is_empty())
                .map(str::to_string)
                .ok_or_else(|| format!("terminal {} has no {key} label", context.pane))
        };
        return Ok(Context::core(
            &label("crew.core")?,
            &label("herdr.space")?,
            &label("herdr.tab")?,
            &context.pane,
        ));
    }
    let pane = rpc(&context, "pane.get", json!({"pane_id":context.pane}))?;
    pane_context(&pane, context.socket)
}

/// The live place of a crew Codex role: the first inherited one that has a binding in `root`.
fn inherited_context(root: &Path) -> Result<Option<Context>, String> {
    let mut first = None;
    let mut error = None;
    for candidate in inherited_contexts()? {
        let live = match live_context(candidate) {
            Ok(live) => live,
            Err(e) => {
                error.get_or_insert(e);
                continue;
            }
        };
        if path(root, "bindings", &context_key(&live)).exists() {
            return Ok(Some(live));
        }
        first.get_or_insert(live);
    }
    match (first, error) {
        (None, Some(e)) => Err(e),
        (first, _) => Ok(first),
    }
}

/// The global hook must establish local ownership before consulting a possibly stale
/// Herdr environment. The terminal identity is only available from the live pane and is
/// still checked against the exact binding after this preflight.
fn has_inherited_binding(root: &Path, context: &Context) -> Result<bool, String> {
    let directory = root.join(RUNTIME).join("bindings");
    files::validate(root, &directory, files::Kind::Directory)?;
    if !directory.exists() {
        return Ok(false);
    }
    for entry in fs::read_dir(directory).map_err(|e| e.to_string())? {
        let binding: Binding = read(root, &entry.map_err(|e| e.to_string())?.path())?;
        if binding.context.socket == context.socket
            && binding.context.workspace == context.workspace
            && binding.context.tab == context.tab
            && binding.context.pane == context.pane
        {
            return Ok(true);
        }
    }
    Ok(false)
}

fn validate_live(snapshot: &Snapshot, context: &Context, cwd: &Path) -> Result<(), String> {
    if cwd.canonicalize().map_err(|e| e.to_string())?
        != snapshot.cwd.canonicalize().map_err(|e| e.to_string())?
    {
        return Err("Codex hook working directory does not match its role snapshot".into());
    }
    git::verify_checkout(&snapshot.root, cwd)?;
    if context.on_core() {
        let t = crate::hc::Hc::from_env().get(&context.pane)?;
        // The crew may live in any space: its terminals carry the project id. A crew made
        // before that label lives in the space named after the project.
        let project = crate::hc::project_id(&snapshot.root);
        let ours = match t["labels"]["crew.project"].as_str() {
            Some(p) => p == project,
            None => context.workspace == project,
        };
        if !ours || t["labels"]["herdr.space"] != context.workspace.as_str() {
            return Err("crew space belongs to another project".into());
        }
        if t["labels"]["herdr.tab"] != context.tab.as_str() {
            return Err("crew tab moved to another terminal".into());
        }
        if t["labels"]["crew.tab"] != snapshot.name.as_str() {
            return Err("crew tab was renamed or belongs to another role".into());
        }
        return Ok(());
    }
    let workspaces = rpc(context, "workspace.list", json!({}))?;
    let workspace = workspaces["workspaces"]
        .as_array()
        .and_then(|items| {
            items
                .iter()
                .find(|w| w["workspace_id"] == context.workspace)
        })
        .ok_or("crew workspace is missing")?;
    if workspace["label"] != snapshot.workspace {
        return Err("crew workspace was renamed or belongs to another project".into());
    }
    let tabs = rpc(
        context,
        "tab.list",
        json!({"workspace_id":context.workspace}),
    )?;
    let tab = tabs["tabs"]
        .as_array()
        .and_then(|items| items.iter().find(|t| t["tab_id"] == context.tab))
        .ok_or("crew tab is missing")?;
    if tab["label"] != snapshot.name {
        return Err("crew tab was renamed or belongs to another role".into());
    }
    Ok(())
}

#[derive(Deserialize)]
struct HookInput {
    hook_event_name: String,
    session_id: String,
    cwd: PathBuf,
    source: String,
}

fn process_hook(input: HookInput) -> Result<Option<String>, String> {
    if input.hook_event_name != "SessionStart" {
        return Ok(None);
    }
    if std::env::var("CODEX_THREAD_ID")
        .ok()
        .is_some_and(|id| !id.is_empty() && id != input.session_id)
    {
        return Ok(None);
    }
    if !matches!(
        input.source.as_str(),
        "startup" | "resume" | "clear" | "compact"
    ) || !session_valid(&input.session_id)
    {
        return Err("unsupported Codex session event or invalid session ID".into());
    }
    let root = match git::main_root(&input.cwd) {
        Ok(root) => root,
        Err(_) => return Ok(None),
    };
    let explicit = std::env::var("CREW_CODEX_BINDING")
        .ok()
        .filter(|token| !token.is_empty());
    // Most Codex sessions are unrelated to crew, even when launched from Herdr.
    if explicit.is_none() && !root.join(RUNTIME).join("bindings").exists() {
        return Ok(None);
    }
    // The first place with a binding wins. A TUI pane named by a binding, or an explicit
    // binding, must resolve: then a failure is reported rather than taken as no crew session.
    let mut found = None;
    let mut failure = None;
    for candidate in inherited_contexts()? {
        let claimed = explicit.is_some()
            || (!candidate.on_core() && has_inherited_binding(&root, &candidate)?);
        // A core terminal's id, space and tab are in its labels, not its environment.
        if !claimed && !candidate.on_core() {
            continue;
        }
        match live_context(candidate) {
            Ok(live) if path(&root, "bindings", &context_key(&live)).exists() => {
                found = Some(live);
                break;
            }
            Ok(_) => {}
            Err(e) if claimed => {
                failure.get_or_insert(e);
            }
            // Not a crew terminal, or no core to ask: not a crew session.
            Err(_) => {}
        }
    }
    let Some(context) = found else {
        return match (failure, &explicit) {
            (Some(e), _) => Err(e),
            (None, Some(_)) => Err("Codex pane binding does not match its saved context".into()),
            (None, None) => Ok(None),
        };
    };
    let binding_path = path(&root, "bindings", &context_key(&context));
    let _lock = Lock::acquire(&root)?;
    let binding: Binding = read(&root, &binding_path)?;
    if binding.context != context
        || explicit
            .as_ref()
            .is_some_and(|token| *token != binding.token)
    {
        return Err("Codex pane binding does not match its saved context".into());
    }
    let snapshot = snapshot(&root, &binding.token)?;
    let actual_home = integration::home()?;
    let canonical = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    if canonical(&actual_home) != canonical(&snapshot.codex_home) {
        return Err("the pane uses a different Codex home than its launch snapshot; start it with the configured CODEX_HOME".into());
    }
    validate_live(&snapshot, &context, &input.cwd)?;
    let state_path = path(&root, "sessions", &snapshot.token);
    if state_path.exists() {
        let state: Session = read(&root, &state_path)?;
        if state.context != context {
            return Err("this Codex session is already bound to another pane".into());
        }
        if state.id != input.session_id && input.source != "clear" {
            if explicit.is_none() && input.source == "startup" {
                return Ok(None);
            }
            return Err(
                "Codex resumed a different conversation than the saved crew session".into(),
            );
        }
    } else if input.source != "startup" {
        return Err("Codex has no initial session binding to recover".into());
    }
    let claim_path = path(&root, "claims", &input.session_id);
    if claim_path.exists() {
        let owner: String = read(&root, &claim_path)?;
        if owner != snapshot.token {
            return Err("Codex session is owned by another crew role".into());
        }
    }
    write(&root, &claim_path, &snapshot.token)?;
    write(
        &root,
        &state_path,
        &Session {
            id: input.session_id.clone(),
            context: context.clone(),
        },
    )?;
    if context.on_core() {
        // herdr-core restores nothing: the label tells `up` to type `codex-resume <token>`.
        crate::hc::Hc::from_env()
            .set_label(&context.pane, "crew.session", &snapshot.token)
            .map_err(|e| format!("cannot record the Codex session for recovery: {e}"))?;
        // Kept beyond the terminal too, so that `up` resumes it after the tab is gone. Best
        // effort: the terminal's label still serves while it lives.
        let _ = crate::sessions::record(&root, &snapshot.name, "codex", &snapshot.token);
        return Ok(Some(snapshot.prompt));
    }
    // Keep native identity and crew recovery in separate report sequences. The native hook
    // runs concurrently; neither report acquires lifecycle authority over screen detection.
    let start = Instant::now();
    loop {
        let sequence = u64::try_from(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(|e| e.to_string())?
                .as_nanos(),
        )
        .map_err(|_| "session sequence overflow")?;
        rpc(
            &context,
            "pane.report_agent_session",
            json!({"pane_id":context.pane,"source":"herdr:codex","agent":"codex","seq":sequence,"agent_session_id":input.session_id,"session_start_source":input.source}),
        )?;
        let pane = rpc(&context, "pane.get", json!({"pane_id":context.pane}))?;
        if pane["pane"]["agent_session"]["value"] != input.session_id {
            if start.elapsed() >= Duration::from_secs(5) {
                return Err("Herdr did not accept the Codex session identity".into());
            }
            sleep(Duration::from_millis(100));
            continue;
        }
        // No session ID on this report: Herdr's native reference was verified above.
        let response = rpc(
            &context,
            "pane.report_agent_session",
            json!({"pane_id":context.pane,"source":"herdr-crew:codex","agent":"codex","seq":sequence,"resume_argv":["herdr-crew","codex-resume",snapshot.token]}),
        );
        match response {
            Ok(_) => break,
            Err(error)
                if error.contains("resume_not_accepted")
                    && start.elapsed() < Duration::from_secs(5) =>
            {
                sleep(Duration::from_millis(100))
            }
            Err(error) => {
                return Err(format!(
                    "cannot register configured Codex recovery: {error}"
                ));
            }
        }
    }
    Ok(Some(snapshot.prompt))
}

/// Hook errors must be JSON with exit status zero; a failing command hook is advisory in Codex.
pub fn hook() {
    let result = (|| {
        let mut input = String::new();
        std::io::stdin()
            .take(32 * 1024 + 1)
            .read_to_string(&mut input)
            .map_err(|e| e.to_string())?;
        if input.len() > 32 * 1024 {
            return Err("Codex hook input exceeds 32 KiB".into());
        }
        process_hook(
            serde_json::from_str(&input).map_err(|e| format!("invalid Codex hook input: {e}"))?,
        )
    })();
    let output = match result {
        Ok(Some(prompt)) => {
            json!({"hookSpecificOutput":{"hookEventName":"SessionStart","additionalContext":prompt}})
        }
        Ok(None) => json!({}),
        Err(error) => {
            json!({"continue":false,"stopReason":format!("herdr-crew: {error}"),"systemMessage":format!("herdr-crew: {error}")})
        }
    };
    println!("{output}");
}

pub fn resume(token: &str, root_flag: Option<&Path>) -> Result<(), String> {
    if !token_valid(token) {
        return Err("invalid Codex binding token".into());
    }
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    let root = git::main_root(root_flag.unwrap_or(&cwd))?;
    let snapshot = snapshot(&root, token)?;
    integration::preflight_home(
        &snapshot.cwd,
        &snapshot.options,
        &root,
        &snapshot.codex_home,
        snapshot.tree,
    )?;
    let context =
        inherited_context(&root)?.ok_or("run codex-resume inside the role's Herdr tab")?;
    validate_live(&snapshot, &context, &cwd)?;
    let id;
    {
        let _lock = Lock::acquire(&root)?;
        let mut session: Session = read(&root, &path(&root, "sessions", token))?;
        if !session_valid(&session.id) {
            return Err("saved Codex session ID is invalid".into());
        }
        if context.on_core() {
            let others = crate::hc::Hc::from_env().live_with("crew.session", token)?;
            if others.iter().any(|address| *address != context.pane) {
                return Err(
                    "the saved Codex session is already present in another terminal".into(),
                );
            }
        }
        let workspaces = if context.on_core() {
            json!({"workspaces": []})
        } else {
            rpc(&context, "workspace.list", json!({}))?
        };
        for ws in workspaces["workspaces"]
            .as_array()
            .ok_or("missing workspaces")?
        {
            let panes = rpc(
                &context,
                "pane.list",
                json!({"workspace_id":ws["workspace_id"]}),
            )?;
            for pane in panes["panes"].as_array().ok_or("missing panes")? {
                if pane["pane_id"] != context.pane
                    && pane["agent_session"]["agent"] == "codex"
                    && pane["agent_session"]["value"] == session.id
                {
                    return Err("the saved Codex session is already present in another pane".into());
                }
            }
        }
        id = session.id.clone();
        session.context = context.clone();
        write(&root, &path(&root, "sessions", token), &session)?;
        bind(&snapshot, context)?;
    }
    let mut command = Command::new("codex");
    command
        .arg("resume")
        .args(snapshot.options.args())
        .args(crew_overrides(snapshot.tree))
        .arg(id)
        .current_dir(&snapshot.cwd)
        .env("CREW_CODEX_BINDING", token)
        .env("CODEX_HOME", &snapshot.codex_home)
        .env_remove("CODEX_THREAD_ID")
        .env_remove("CLAUDECODE")
        .env_remove("CLAUDE_CODE_CHILD_SESSION")
        .env_remove("CLAUDE_CODE_ENTRYPOINT");
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        Err(format!("could not resume Codex: {}", command.exec()))
    }
    #[cfg(not(unix))]
    {
        command.status().map(|_| ()).map_err(|e| e.to_string())
    }
}

/// Project-local discovery for optional host thread tools. A binding is a candidate,
/// not proof that its process is alive or reachable on the caller's app server.
/// Read only current binding files, never historical snapshots or global Codex history.
pub fn peers(c: &Config) -> Result<Value, String> {
    let directory = c.root.join(RUNTIME).join("bindings");
    files::validate(&c.root, &directory, files::Kind::Directory)?;
    let mut peers = Vec::new();
    if directory.exists() {
        let _lock = Lock::acquire(&c.root)?;
        for entry in fs::read_dir(directory).map_err(|e| e.to_string())? {
            let file = entry.map_err(|e| e.to_string())?.path();
            let binding: Binding = read(&c.root, &file)?;
            if file != path(&c.root, "bindings", &context_key(&binding.context)) {
                return Err("Codex binding filename does not match its context".into());
            }
            let snapshot = snapshot(&c.root, &binding.token)?;
            if snapshot.workspace != c.label || c.session_role(&snapshot.name).is_none() {
                continue;
            }
            let session_path = path(&c.root, "sessions", &binding.token);
            files::validate(&c.root, &session_path, files::Kind::File)?;
            if !session_path.exists() {
                continue;
            }
            let session: Session = read(&c.root, &session_path)?;
            if session.context != binding.context {
                // A cold Herdr restart creates a new terminal binding for the same
                // snapshot. The old binding file remains, but is no longer a candidate.
                continue;
            }
            // Host tools address conversation UUIDs, never display names or collaboration paths.
            if !messaging::uuid(&session.id) {
                continue;
            }
            let owner: String = read(&c.root, &path(&c.root, "claims", &session.id))?;
            if owner != binding.token {
                return Err("Codex peer conversation is owned by another binding".into());
            }
            peers.push(json!({
                "role": snapshot.name,
                "threadId": session.id,
                "cwd": snapshot.cwd,
            }));
        }
    }
    peers.sort_by(|a, b| {
        a["role"]
            .as_str()
            .cmp(&b["role"].as_str())
            .then_with(|| a["threadId"].as_str().cmp(&b["threadId"].as_str()))
    });
    Ok(json!({
        "schemaVersion": 1,
        "root": c.root,
        "workspace": c.label,
        "verificationRequired": true,
        "peers": peers,
    }))
}

pub fn list(root: &Path) -> Result<(), String> {
    let directory = root.join(RUNTIME).join("snapshots");
    files::validate(root, &directory, files::Kind::Directory)?;
    if !directory.exists() {
        println!("herdr-crew: no saved Codex crew sessions");
        return Ok(());
    }
    let mut rows = Vec::new();
    for entry in fs::read_dir(directory).map_err(|e| e.to_string())? {
        let file_path = entry.map_err(|e| e.to_string())?.path();
        let token = file_path
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or("invalid snapshot filename")?;
        let snapshot = snapshot(root, token)?;
        let state_path = path(root, "sessions", token);
        let id = if state_path.exists() {
            read::<Session>(root, &state_path)?.id
        } else {
            "not-yet-bound".into()
        };
        if !session_valid(&id) {
            return Err("invalid saved Codex session ID".into());
        }
        rows.push((snapshot.name, token.to_string(), id));
    }
    rows.sort();
    println!("ROLE  BINDING  SESSION");
    for (name, token, id) in rows {
        println!("{name}  {token}  {id}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn binding_keys_include_terminal_and_server() {
        let mut a = Context {
            socket: "/server-a".into(),
            workspace: "w1".into(),
            tab: "w1:t1".into(),
            pane: "w1:p1".into(),
            terminal: "term1".into(),
        };
        let first = context_key(&a);
        a.socket = "/server-b".into();
        assert_ne!(first, context_key(&a));
        a.socket = "/server-a".into();
        a.terminal = "term2".into();
        assert_ne!(first, context_key(&a));
    }
    #[test]
    fn tokens_and_session_ids_cannot_escape_runtime_paths() {
        assert!(token_valid(&new_token().unwrap()));
        for value in ["", "../other", "--last", "a/b", "a\nb"] {
            assert!(!session_valid(value));
            assert!(!token_valid(value));
        }
        assert!(session_valid("1234-abcd"));
    }
    #[test]
    fn context_bound_includes_runtime_guidance() {
        let config = crate::config::tests::basic();
        assert!(
            context_prompt(&config, "acme-lead", "hello")
                .unwrap()
                .contains("/r/acme/.herdr/status.json")
        );
        assert!(context_prompt(&config, "acme-lead", &"a".repeat(MAX_CONTEXT)).is_err());

        let mut wiki = crate::config::tests::basic();
        wiki.memory.mode = crate::config::MemoryMode::Wiki;
        wiki.memory.dir = Some(std::path::PathBuf::from("/m/acme-0123abcd"));
        let wiki_prompt = context_prompt(&wiki, "acme-lead", "hello").unwrap();
        assert!(
            wiki_prompt.contains(&wiki.effective_board_path().display().to_string()),
            "{wiki_prompt}"
        );
        assert!(
            wiki_prompt.contains("/m/acme-0123abcd/SCHEMA.md"),
            "{wiki_prompt}"
        );
        assert!(!wiki_prompt.contains(".herdr/status.json"), "{wiki_prompt}");
    }

    #[test]
    fn snapshot_preserves_extra_dirs_and_stays_legacy_compatible() {
        let legacy = Snapshot {
            version: FORMAT,
            token: "0".repeat(32),
            root: PathBuf::from("/r/acme"),
            cwd: PathBuf::from("/r/acme"),
            name: "acme-lead".into(),
            workspace: "acme".into(),
            prompt: "hello".into(),
            options: CodexOptions::default(),
            codex_home: PathBuf::from("/home/u/.codex"),
            extra_dirs: Vec::new(),
            tree: false,
        };
        let legacy_json = serde_json::to_string(&legacy).unwrap();
        assert!(!legacy_json.contains("extra_dirs"), "{legacy_json}");
        let parsed_legacy: Snapshot = serde_json::from_str(&legacy_json).unwrap();
        assert!(parsed_legacy.extra_dirs.is_empty());

        let with_mem = Snapshot {
            extra_dirs: vec![PathBuf::from("/tmp/mem-store")],
            ..legacy
        };
        let mem_json = serde_json::to_string(&with_mem).unwrap();
        let mut parsed: Snapshot = serde_json::from_str(&mem_json).unwrap();
        for dir in parsed.extra_dirs.clone() {
            parsed.options.add_extra_dir(dir);
        }
        assert_eq!(
            parsed.options.args(),
            ["--no-daemon", "--add-dir", "/tmp/mem-store"]
        );
    }
}
