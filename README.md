# herdr-crew

[![CI](https://github.com/rarce/herdr-crew/actions/workflows/ci.yml/badge.svg)](https://github.com/rarce/herdr-crew/actions/workflows/ci.yml)
[![Dependency audit](https://github.com/rarce/herdr-crew/actions/workflows/audit.yml/badge.svg)](https://github.com/rarce/herdr-crew/actions/workflows/audit.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Release](https://img.shields.io/github/v/release/rarce/herdr-crew)](https://github.com/rarce/herdr-crew/releases)

**Bring up a team of Claude Code, Codex, pi and agy sessions, one per role, from a file you keep in the repository.**

herdr-crew is a [herdr](https://herdr.dev/) plugin. You describe the project's roles once in `.herdr/crew.toml`: their prompts, whether each works in its own git worktree, and which one coordinates. After that, `cd repo && herdr` opens the project's workspace with a tab per role running its selected coding agent, plus a tab with a live status board.

![The status board of an example project, tinylink: one box per role with what it is doing now and next, what the sessions are waiting on from you, and recent events](docs/images/board.png)

- **One command, idempotent.** `up` creates the workspace, the role tabs and their worktrees, and starts each agent with its prompt. Run it again and it only fills in what is missing; it never starts a second agent for a live role.
- **Starts with herdr.** With the plugin installed, herdr's startup hook brings the project up in the workspace herdr opens. After a herdr restart it repairs only the board and leaves the resumed sessions alone.
- **More hands on demand.** `add` and `close` add or remove extra instances of a role (`dev-2`, `dev-3`…), each in its own worktree if the role asks for one.
- **A status board.** `board` draws `.herdr/status.json`, which the coordinating role keeps up to date, and validates it with the same rules as the JSON Schema it generates from `crew.toml`.
- **Checked configuration.** Unknown keys and placeholders are errors reported with line and column, all at once.

See [the end-to-end demo](docs/demo.md) for one task going from assignment to review, integration and recovery, and [how sessions collaborate](docs/workflows.md#how-sessions-collaborate) for what herdr-crew does and does not coordinate. The design, with its decisions and the herdr behaviour they rely on, is in [docs/design.md](docs/design.md).

## Requirements

- herdr 0.9.1 or later, on macOS or Linux
- Rust 1.89+ (stable) with `cargo`: herdr builds the plugin from source when it installs it
- `git` and the selected agents (`claude`, `codex`, `pi`, `agy`, or a mix) on the `PATH`
- Codex roles require herdr 0.9.3+, Codex CLI 0.160.1+ (0.163.0+ for native message queues), the public crew launcher, and the trusted crew hook described below
- pi roles require herdr 0.9.3+, the crew pi extension (`herdr-crew pi-install`) and herdr's pi integration; they need pi 1.1.0 or newer (`@earendil-works/pi-coding-agent`), whose extension context herdr's pi integration needs to track and resume sessions, and are tested with herdr 0.9.3 and pi 1.1.0
- Antigravity CLI (`agy`) roles require herdr 0.9.5+, the crew `agy` hook (`herdr-crew agy-install`), herdr's `antigravity-cli` integration (`herdr integration install antigravity-cli`) for session restore, and trusting each checkout in plain `agy` before starting roles

## Install

From the [herdr plugin marketplace](https://herdr.dev/plugins/):

```sh
herdr plugin install rarce/herdr-crew
```

herdr clones the repository and runs `sh scripts/build.sh --install-launcher`. This builds the plugin at `bin/herdr-crew` and installs a small public launcher as `~/.local/bin/herdr-crew`. Use `--ref <tag>` to pin a release.

If `~/.local/bin` is not on your `PATH`, add it to your shell configuration. To choose another directory when installing, set `CREW_BIN_DIR` to an absolute path. Relative or empty values are rejected before building because herdr installs from a temporary checkout:

```sh
CREW_BIN_DIR="$HOME/bin" herdr plugin install rarce/herdr-crew
```

The launcher asks herdr for the registered plugin location on each call, including when no server is running. Reinstalling the plugin therefore updates the CLI it runs. It also supports older installed plugins whose binary is still under `target/release/`. An existing command or symlink that is not an owned launcher is preserved; choose another directory if its name conflicts.

From a checkout, for development:

```sh
git clone https://github.com/rarce/herdr-crew
cd herdr-crew
sh scripts/build.sh
herdr plugin link "$PWD"
# Expose the linked plugin on PATH (required for Codex hook and recovery).
target/release/herdr-crew-launcher --install-launcher
```

`plugin link` does not build anything, so run `sh scripts/build.sh` after each update. Without `--install-launcher`, the script only prepares the checkout. The binary's `check` command validates the configuration, prints its location, checks that `git`, `herdr` and the configured agents are executable and prints their versions, validates `worktrees.base` offline, and warns when a running herdr server means `herdr` will only attach. It lists what it does not check: network access to the remote and agent sign-in.

For Claude crews, the binary also works without a registered plugin: run `/path/to/checkout/bin/herdr-crew up` from inside the project, or use `--root`.

Remove the public launcher and the plugin with:

```sh
# If you installed the Codex crew hook, remove it first:
herdr-crew codex-uninstall
herdr-crew --uninstall-launcher
herdr plugin uninstall herdr-crew
```

Launcher removal also works after the plugin has been uninstalled. Use `--bin-dir DIR` to select a directory explicitly; otherwise an installed launcher removes itself, with `CREW_BIN_DIR` taking precedence. `herdr-crew --launcher-help` lists these maintenance options without needing the plugin.

## Quick start

The shortest path is to run `herdr-crew up` inside your Git repository. If the project has no `.herdr/crew.toml` yet, `up` runs the [setup wizard](#configure-a-crew) first: choose a workflow and an agent, review the preview, and once it is saved `up` creates the workspace and starts the sessions. `up --yes` takes the defaults (a solo crew) without asking, and accepts `init`'s options (`--preset`, `--name`, `--agent`, `--topology`, `--base`, `--shared-checkout`, `--no-ignore`, `--memory`). Without a terminal to ask in, and as the `herdr-crew.up` action, `up` does not guess: it explains how to set the crew up and changes nothing. Codex, pi and agy crews still need their one-time setup (`codex-install`, `pi-install`, `agy-install`) before their roles can start; `up` says so if it is missing.

To review the configuration before anything starts:

1. Run `herdr-crew init` inside your Git repository to choose a workflow and create `.herdr/crew.toml`. Review the generated prompts. You can also write [the configuration](#herdrcrewtoml) yourself.
2. Run `herdr-crew check` from the repository, or `herdr-crew up --dry-run` to see the plan.
3. Start herdr from the repository with no herdr server running: `cd repo && herdr`. The startup hook creates the workspace, the role tabs and the board when herdr opens its initial workspace there.

`up` reports what it is bringing up, each step it takes, and a closing summary with each session's outcome (started, already running, left alone and why) and how to open the workspace. When it fails, it ends with troubleshooting steps for the crew at hand: `check`, `up --dry-run`, the Codex or pi setup commands, the worktree base and, for the action, the plugin log. `up` is safe to run again after fixing the cause.

If a herdr server is already running, `herdr` only attaches and its startup hook does not run. Focus this project's workspace and invoke the `herdr-crew.up` action (or run `herdr plugin action invoke herdr-crew.up`). If the project has no workspace yet, run `herdr-crew up --no-attach` from its directory. This also covers a restored server that ignored the project's launch directory. Without the public launcher, find `plugin_root` with `herdr plugin list --plugin herdr-crew --json` and run `<plugin_root>/bin/herdr-crew` directly. A live agent in an unrelated tab such as `1` will prevent new roles from starting; rename that tab to its role if it belongs to the crew, or close it after saving its work.

Each role's tab runs its selected agent with its prompt, in the main checkout or in its own worktree, and gets the `start_message` as its first message:

![The tinylink-dev tab: Claude Code started in .worktrees/tinylink-dev, confirming its role](docs/images/role-dev.png)

The first time `claude` runs in a folder, it asks whether you trust it; answer in each new tab, including each new worktree. The `start_message` is sent anyway and runs once you answer.

**Trust.** Plugins listed in the herdr marketplace are not reviewed. herdr-crew runs the selected agent, `git` and `herdr` on your machine with the prompts in your `crew.toml`; read the source before installing it. Treat a project's `crew.toml` like code: it chooses the agents, their prompts and, for Codex, their sandbox and approval policy, so read it before running `up` in a repository you did not write. Report vulnerabilities privately as described in [SECURITY.md](SECURITY.md).

### Change the default agent

For an existing crew, select a different project default without repeating `init`:

```sh
herdr-crew up --agent codex --no-attach
```

This saves `kind = "codex"` in `.herdr/crew.toml` and starts missing roles with that default. Existing agents keep running, and an explicit `kind` on a role keeps its priority. Names, prompts, worktrees, comments and agent options remain saved. Later `up`, `add` and startup use the new default; recorded conversations still recover with their original agent and settings.

Every new conversation gets a generated runtime block identifying its crew role, effective coding agent and communication channels, including with old configurations that omit `{{PEERS}}`. It replaces obsolete messaging instructions in custom prompts (for example, Claude-only `SendMessage` after switching to Codex) without rewriting your project instructions. In the standard mode, Codex crew sessions are independent conversations: their role names are not `collaboration` agent paths. Sandboxed Codex still needs a final report when it cannot reach herdr; switching agents does not grant permissions. When a live role still runs another agent, `up` warns that its instructions have not changed. See the [Codex](docs/codex-support.md), [Claude](docs/claude-support.md), [pi](docs/pi-support.md) and [Antigravity CLI (`agy`)](docs/agy-support.md) guides, or the [native Codex tree mode](docs/codex-tree-experiment.md).

Preview with `up --agent codex --dry-run`; it does not modify the configuration. Requirements for newly started agents, including Codex hook trust or the pi extension, are checked before saving. If a role's tab remains after its agent exits, `up` continues to offer recovery of that conversation; close the tab before `up` to create a new conversation with the selected agent.

### Know the limits before you start

- **How the crew starts depends on herdr.** With no server running, `cd repo && herdr` brings the project up through the startup hook. With a server already running, `herdr` only attaches: run `herdr-crew up --no-attach` or the `herdr-crew.up` action. After a herdr restart, herdr resumes the sessions and the hook repairs only the board; a tab whose agent stopped gets a resume command from `up`, never a second agent.
- **Sessions follow the handoff protocol in their prompts.** Handoffs go through you, Claude Code's cross-session messaging between Claude roles, or `herdr-crew send`. For bound Codex recipients with Codex 0.163.0+, `send` uses the native message queue by saved UUID; older or unbound sessions receive terminal input. See [how sessions collaborate](docs/workflows.md#how-sessions-collaborate). A Codex sender with default workspace permissions normally cannot reach herdr. Its prompt lists peer routes with a permission qualification; if delivery is blocked, it reports the failure and delivers through commits or its final response. Crew does not expand its permissions.
- **Worktrees start from the remote base.** New role worktrees are created with a detached HEAD from `worktrees.base` (for example `origin/main`). Your uncommitted or unpushed local changes are not in them, so commit and push what the crew needs first. Each session creates a task branch before committing; existing worktrees are reused as they are.
- **Agent names are global to the herdr server.** A live agent named like one of your roles, in any workspace or project, blocks that role. `init` prefixes role names with the project name to avoid collisions.
- **Every role is a running agent.** Each session has its own context and usage, and a crew multiplies both. Start with the smallest preset that can produce a verifiable result.
- **pi roles need setup.** Run `herdr-crew pi-install` once; the extension keeps each role's prompt in its pi session so that a herdr restore brings the role back.
- **Codex roles need setup.** Install and trust the crew hook (`herdr-crew codex-install`, then `/hooks` in Codex). Codex's sandbox and approvals stay in effect, and a Codex board writer in a worktree needs the main checkout's `.herdr` in `additional_dirs`.
- **agy roles need setup.** Run `herdr-crew agy-install` and `herdr integration install antigravity-cli`, and trust each checkout in plain `agy` before launching. For multi-role `agy` crews, `init` configures native tree mode (`agy_tree = true`), using native subagents without Herdr socket access.
- **One command at a time per project.** `up`, `add` and `close` on the same project wait for each other instead of racing.

## Codex and mixed crews

Initialize a Codex crew with:

```sh
herdr-crew init --agent codex --yes
herdr-crew codex-install
```

Open Codex with your usual login and use `/hooks` to review and trust `herdr-crew codex-hook`. Then run `herdr-crew check` and `herdr-crew up --no-attach`. Hook trust is required before launch; crew never bypasses it. Installation merges one stable `SessionStart` handler into `$CODEX_HOME/hooks.json` (default `~/.codex/hooks.json`), preserving native Herdr hooks, other events, user configuration and credentials. `init` and normal crew commands do not install it. Remove only the crew handler with `codex-uninstall`.

The configuration defaults to Claude when `kind` is absent. Set `kind = "codex"` at the top level for a project default, and override it on individual roles:

```toml
version = 1
kind = "codex"

[codex]
sandbox = "workspace-write"
approval_policy = "on-request"

[workspace]
label = "payments"
[board]
tab = "payments-status"
writer = "payments-lead"

[[roles]]
name = "payments-lead"
kind = "claude"
prompt = "Coordinate the delivery and maintain the board."

[[roles]]
name = "payments-dev"
prompt = "Implement only the assigned component."
extra = true

[roles.codex]
profile = "development"
```

`[codex]` sets defaults; `[roles.codex]` overrides individual options. Extra instances inherit their base role's effective kind and options. Model and profile choices are optional and remain yours. Profiles must already exist as `$CODEX_HOME/<name>.config.toml`. Keep hook configuration and trust in the base `config.toml` or `hooks.json`: Codex 0.160.1 does not support profiles on its inspection server, so crew rejects profiles containing `[hooks]` rather than inspecting different hooks from those the session would use.

| Codex option | Values |
| --- | --- |
| `model` | An available model ID; otherwise inherit the user's configuration |
| `profile` | Existing profile name, using letters, digits, `_` and `-` |
| `reasoning_effort` | `none`, `minimal`, `low`, `medium`, `high`, `xhigh`, `max`, `ultra`; the selected model must support it |
| `sandbox` | `read-only`, `workspace-write`, `danger-full-access` |
| `approval_policy` | `on-request`, `never` |
| `search` | `disabled`, `cached`, `live` |
| `additional_dirs` | Existing directories, absolute or relative to the main checkout; `[]` clears inherited additional roots |

Absent options inherit Codex settings. Options for inactive agents are preserved and validated but only the selected agent's options are used. Arbitrary `args` are unsupported. Crew starts the interactive CLI through native Herdr `agent start`, using `--no-daemon` to keep each pane's hook context local.

Codex role instructions prefer `codex_tui.send_message_to_thread` for independent Codex peers when the host exposes it. Verify the recipient's role, project and checkout with `read_thread`. If `list_threads` omits a role, use `herdr-crew --root <project> codex-peers` to find candidate thread IDs from current project bindings, then verify with `read_thread`. Keep native prompts within 1,000 UTF-8 bytes and omit model overrides unless requested. Ask the recipient to acknowledge the assignment and verify the reply with `read_thread`, using `wait_threads` if needed.

Before assigning work, run `herdr-crew --root <project> send --check <role>` in the lead's environment. It checks whether the process can reach Herdr, resolves the running recipient and reports the crew route it would choose. Queue-store writes, terminal submission and optional Codex host delivery are untested by this probe. If the host thread send explicitly fails at `thread/resume` with `already has an active writer`, leave the live writer in place and use the crew route once. If the outcome is uncertain, check the recipient's history or wait for acknowledgment before any retry. With exit 77 from the crew route, an operator can relay the assignment in the recipient's pane or use `send` from a terminal that already has access. See [Codex handoff configurations](docs/codex-support.md#live-peer-handoff).

`herdr-crew send <role>` resolves a running Codex role to its bound conversation and queues the framed message with `codex queue --thread <UUID> --message ...` on Codex 0.163.0+. Native delivery works with `--no-daemon`, including while the recipient is working: Codex processes the queue after the current turn. The role name remains scoped to this crew; delivery does not depend on Codex's display names. The command uses the recipient's saved `CODEX_HOME` and profile, including a profile-specific `sqlite_home`, keeps the same repeat and dialog checks, and never retries a failed native delivery through terminal input. Sending still requires access to herdr and to the recipient's Codex home and queue store; this adds no sandbox permissions.

Both the recipient's recorded launch version and the installed CLI must support native queues. Existing sessions with older or unversioned bindings keep terminal delivery until configured recovery through `codex-resume` records the newer version. Updating the executable alone does not change a running process.

Role context is additive; crew does not replace Codex's built-in instructions or edit shared repository `AGENTS.md` files. The complete rendered context, including absolute board guidance, is capped at 64 KiB; larger prompts fail before launching. The handler disables Codex's default context spilling within that bound. See [Codex hooks](https://learn.chatgpt.com/docs/hooks).

Each activation saves instructions, explicit options, working directory and Codex home under `.herdr/codex/`. `init` adds `/.herdr/codex/` to `.gitignore`; add that rule when upgrading an existing crew. A conversation keeps its snapshot across resume, clear and compaction, even when `crew.toml` changes. Herdr persists a short command that invokes the public launcher to recover the conversation with its saved settings. Keep those runtime files and the main checkout available for restoration. Deleted or incompatible snapshots produce an error rather than a new conversation.

For manual recovery, find the binding with `herdr-crew codex-list`, then run `herdr-crew codex-resume <binding>` inside the matching role tab and checkout. Recovery never resends `start_message`. Renamed tabs/workspaces and duplicate session ownership are rejected. Following a Herdr restart, crew's `startup` continues to repair only the board.

Codex sandbox permissions remain in effect. Git metadata can require approvals even in workspace-write mode. If a board writer uses a worktree, explicitly include the main checkout's `.herdr` directory in `additional_dirs` when it needs to write the board. Crew supplies absolute board/schema paths and does not automatically grant access to the entire main checkout. `check` validates only the agents selected by the crew; repairing an existing board does not require a working Codex installation or trusted hook.

### Native Codex tree mode (`codex_tree = true`)

For multi-role Codex presets (`review`, `parallel`, `research`), `herdr-crew init` and first-time `herdr-crew up` let you choose between **tabs** (default: independent Herdr tabs with optional worktrees) and **tree** (`--topology tree`, writing `codex_tree = true`):

```sh
herdr-crew init --agent codex --preset review --topology tree --yes
```

In tree mode, Herdr starts one Codex coordinator tab and the status board tab, without `[worktrees]` or a Git remote requirement. The coordinator spawns manifest worker roles as native subagents in the same collaboration tree (`spawn_agent` / `followup_task` / `list_agents`); each worker's final response returns to the coordinator automatically without Herdr socket access, keeping `workspace-write` permissions intact. Inspect worker threads with Codex `/subagents`.

Each worker's model and reasoning effort go in `[[codex_workers]]` (written by setup, one entry per manifest worker, and editable with `herdr-crew config`). The coordinator passes them to `spawn_agent` with `fork_turns = "none"`; a worker that sets only one gets the coordinator's value for the other, and a worker that sets neither is spawned without them, so it inherits the coordinator's (or Codex's `agents.default_subagent_*` settings, if you set them). Model profiles set only the coordinator. Passing these parameters was verified with Codex 0.172.0; leave the entries empty on older versions:

```toml
[[codex_workers]]
name = "dev"            # the worker's task_name in the manifest
model = "gpt-6.2-sol"
reasoning_effort = "medium"

[[codex_workers]]
name = "reviewer"       # no options: inherits the coordinator's model and effort
```

Tree mode requires Codex 0.163.0+ (enforced by `check`, `up` and `codex-resume`); herdr-crew launches the coordinator from `up` and resumes it through `herdr-crew codex-resume` (Herdr's restore command) with `-c features.multi_agent_v2=true`, so those paths need no change to `~/.codex/config.toml`. Keep `features.multi_agent_v2 = true` there if you resume the coordinator any other way, such as a plain `codex resume <id>` or Herdr's fallback when the crew hook never reported its resume command. It runs all workers in the shared main checkout (for `parallel`, assign disjoint files before parallel edits). Only the coordinator writes `.herdr/status.json`, tracking itself and any active or tracked subagent workers in `sessions[]`. `experimental_codex_tree = true` remains accepted as a backward-compatible alias, and `experiments/codex_tree.py` remains available for converting an existing multi-tab crew into a disposable checkout. See the [native Codex tree guide](docs/codex-tree-experiment.md) for preparation, communication details, recovery requirements and limits.

## Claude Code options

Claude roles take optional launch options, with project defaults in `[claude]` and per-role overrides in `[roles.claude]`:

```toml
[claude]
effort = "high"

[[roles]]
name = "payments-reviewer"
prompt = "Review the delivered commit."

[roles.claude]
model = "opus"
```

| Claude option | Values |
| --- | --- |
| `model` | An alias (`fable`, `opus`, `sonnet`, `haiku`) or a full model name; passed as `--model` |
| `effort` | `low`, `medium`, `high`, `xhigh`, `max`; passed as `--effort` |
| `fallback_model` | Comma-separated models to try when the main one is busy or unavailable; `--fallback-model` |

Absent options keep Claude Code's own settings. Options apply when crew starts a conversation; herdr resumes Claude sessions without them, so see [models and effort](docs/models.md#when-a-change-takes-effect) for what a restart keeps.

## pi

[pi](https://pi.dev/) roles start through herdr's native `agent start --kind pi`. Initialize a pi crew with:

```sh
herdr-crew init --agent pi --yes
herdr-crew pi-install
herdr-crew check
```

herdr resumes pi with a plain `pi --session <file>`, and pi builds its system prompt anew on every start, so a prompt passed on the command line would be gone after a restore. `pi-install` writes one extension, `herdr-crew.ts`, to pi's global extensions directory (`$PI_CODING_AGENT_DIR/extensions`, default `~/.pi/agent/extensions`). A fresh role starts with `--herdr-crew-role <name> --herdr-crew-prompt <.herdr/prompts/<name>.txt>`; the extension saves the prompt in the session file as a custom entry (not sent as a message), names the session after the role, and appends the prompt to pi's system prompt on every turn. A resumed session finds its entry and keeps its role, unchanged even when `crew.toml` changes; `/new` and `/fork` inside a role carry it over from the session they leave, even before its first reply. `/resume` or `/reload` of a session without the entry leaves it alone: that conversation runs without the role and is not marked. A pi role's `start_message` must not start with `@`, which pi reads as a file to attach. If the prompt file cannot be read, is empty or exceeds the cap, the extension shows the error and stops pi before the first request. The role's provider, model and thinking level are launch flags; pi records them in a new session and restores them on resume. The rendered prompt is capped at 64 KiB.

`up` and `check` require herdr 0.9.3 or newer (executable and running server), pi 1.1.0 or newer and the installed extension to match this version exactly; run `pi-install` again after updating herdr-crew. Without the extension, pi refuses the crew flags, so a role never starts without its prompt. `pi-uninstall` removes only that file, and neither command touches a file it did not write. `init` and the other commands do not install it.

Pi 1.3.0 also passes the isolated Herdr lifecycle and messaging experiment: separate role tabs, role context on custom-message turns, restored active tools and the same conversations after a restart. The optional `pi-sessions` package is loaded only by the [experiment](docs/pi-sessions-experiment.md); standard `up` keeps its existing messaging behavior. See the [pi support investigation](docs/pi-support.md) for release differences and validation scope.

```toml
kind = "pi"

[pi]                      # optional defaults for pi roles
provider = "anthropic"

[[roles]]
name = "payments-dev"
prompt = '''Implement your assigned component in your worktree.'''

[roles.pi]
model = "sonnet"
thinking = "high"
```

| pi option | Values |
| --- | --- |
| `provider` | A provider pi knows; pi 1.3.0 requires an effective `model` when this is set |
| `model` | A model pattern or ID, as for `pi --model` |
| `thinking` | `off`, `minimal`, `low`, `medium`, `high`, `xhigh`, `max` |

Crew validates the effective provider/model combination after applying defaults and role overrides. An active pi role with a provider and no model fails before startup; partial settings for inactive agents remain saved and are checked when switching to pi. Pi clamps the requested thinking level to what the selected model supports.

`[pi]` sets defaults and `[roles.pi]` overrides individual options; extras inherit their base role's. Options for an inactive agent remain saved for a later switch and are not passed to the selected agent. If a pi tab loses its agent, `up` suggests `pi --session <file>` with the session herdr recorded; the extension restores the role from it. A role whose conversation never sent a request has no session file to resume: close its tab and run `herdr-crew up`. Pi's project trust controls resource loading, rather than approving each tool call; a pi role can run commands with the permissions of its process. See [pi's trust and isolation model](https://pi.dev/docs/latest/security).

## Antigravity CLI (`agy`)

[Antigravity CLI (`agy`)](https://antigravity.google/docs/cli/reference/) roles start through herdr's native `agent start --kind agy` and deliver role prompts via a `SessionStart` lifecycle hook. Set up an `agy` crew with:

```sh
herdr-crew init --agent agy --preset review --yes
herdr-crew agy-install
herdr integration install antigravity-cli
```

Before starting roles for the first time in a checkout, open plain `agy` in that directory and approve folder trust (`trustedWorkspaces` in `~/.gemini/antigravity-cli/settings.json`), then exit and run `herdr-crew check`. In untrusted checkouts, `agy` can send `--prompt-interactive` before running global `SessionStart` hooks; `check`, `up` and `add` verify folder trust before launching. `agy-install` registers a `"herdr-crew"` entry in `~/.gemini/config/hooks.json` without touching other hooks; `agy-uninstall` removes only that entry.

### Tree mode (multi-role `agy` crews)

For multi-role `agy` presets (`review`, `parallel`, `research`), `init` and first-time `up` always configure **tree mode** (`agy_tree = true`). Herdr opens one coordinator tab (`<name>-lead`) and the status board tab, without `[worktrees]` or a Git remote requirement (`solo` still creates a single `dev` role without `agy_tree`).

The coordinator delegates manifest workers via Antigravity's native subagent tools (`invoke_subagent`, `send_message`, `manage_subagents`):

- Implementers use `TypeName: "self"` with `Workspace: "share"` for isolated native git worktrees (or `Workspace: "inherit"` in `review --shared-checkout`).
- Reviewers and researchers use `TypeName: "research"` with `Workspace: "inherit"` (read-only).
- Worker communication stays inside `agy` with zero Herdr socket access, so `agy`'s default `auto` mode and terminal sandbox work without friction.
- Only the coordinator writes `.herdr/status.json`, tracking itself and any active or tracked native subagent workers in `sessions[]` using valid lowercase worker names (e.g. `dev`, `reviewer`); subagent messages never grant user approval.

```toml
version = 1
kind = "agy"
agy_tree = true

[agy]
model = "gemini-4-neon"
effort = "high"

[workspace]
label = "payments"

[board]
tab = "payments-status"
writer = "payments-lead"

[[roles]]
name = "payments-lead"
prompt = '''You are {{NAME}} in {{REPO}}. Coordinate the manifest workers via invoke_subagent.'''
```

### Independent tabs (existing or mixed-agent configs)

Existing or manually authored multi-tab `agy` configurations (without `agy_tree = true`, for example mixed-agent crews combining `agy` with `claude`/`codex`/`pi`, or separate Herdr tabs per role) remain supported at runtime. Independent `agy` tabs communicate via `herdr-crew send`; note that `agy`'s terminal sandbox (`--sandbox` / `--mode auto`) normally blocks access to the local Herdr socket outside the workspace unless allowed.

| `agy` option | Values |
| --- | --- |
| `model` | A base model ID (e.g. `gemini-4-argon`, `gemini-4-neon`, `gemini-4-hydrogen`, `gemini-3.8-flash`); passed as `--model` |
| `effort` | `low`, `medium`, `high`, `xhigh`, `max`; passed as `--effort` (cannot combine with effort-suffixed model slugs or `orchestrator`) |
| `mode` | `accept-edits`, `auto`, `plan`; passed as `--mode` |
| `sandbox` | `true` to pass `--sandbox` |
| `additional_dirs` | Existing directories, absolute or relative to the main checkout; repeatable `--add-dir` |

`[agy]` sets defaults and `[roles.agy]` overrides individual options. `experimental_agy_tree = true` remains accepted as a backward-compatible alias for `agy_tree = true`.

### Recovery

Herdr restores `agy` sessions with `agy --conversation <id>`. Because the `SessionStart` hook injects the role prompt as a persisted `systemMessage` and atomically consumes its one-shot binding, restored sessions retain their role instructions without leaking them to subagents. In tree mode, after a restore the coordinator checks `manage_subagents (Action: "list")` first to reuse any surviving worker `conversationId` via `send_message`, and reports recovery failures rather than spawning duplicate workers. See [Antigravity CLI (`agy`) support](docs/agy-support.md) for details.

## Herdr app (herdr-core), experimental

Herdr TUI is being replaced by [herdr-core](https://herdr.dev/core/) (`hc`) and the Herdr app.
herdr-crew can bring a crew up on herdr-core:

```sh
# from a terminal of the Herdr app (it sets HC_TERMINAL_ID), or anywhere with:
CREW_HOST=herdr-core herdr-crew up
```

- **What you get.** Each role and the board run in a kept herdr-core terminal. Their labels
  (`herdr.space`, `herdr.tab`) make the app (and wooloo) show them as tabs of one space.
  `up` is idempotent, `add`/`close` manage extra instances, and `send` types the framed
  message into the receiver's terminal.
- **Which space.** A new crew joins the space `up` runs in (the "Crew" dialog uses the
  focused space), and that space keeps its name. The crew stays in that space: a later `up`,
  from any space, finds it by its `crew.project` label. Run from no app terminal, or from
  another project's crew tab, `up` gives the crew a space of its own, named after it.
- **Detection.** Crew uses herdr-core when it runs inside a herdr-core terminal, unless
  `CREW_HOST=herdr` is set. Herdr TUI plugin actions always use the TUI, and so does a
  Herdr TUI pane opened inside an app terminal.
- **Every agent.** Claude Code, Codex, pi and agy roles all run on herdr-core, with the same
  one-time setup as on the TUI (`codex-install`, `pi-install`, `agy-install`). `send` types
  into the receiver's terminal; the native Codex queue is TUI-only.
- **Names.** The app names tabs only while its window is open. `up` and `add` (and so the
  "Crew" dialog) name the space and any unnamed crew tab, and put the tabs back in the
  crew's order, whenever the window is open. A tab you renamed keeps your name.
- **After a core restart** the roles come back as shells until you run `herdr-crew up` (or
  "Bring the crew up" in the dialog). It resumes each conversation in its terminal
  (`claude --resume`, `pi --session-id`, `agy --conversation`, `herdr-crew codex-resume`)
  and restarts the board. A Claude role that died before saving its first message starts a
  new conversation instead.
- **Resume a previous crew.** Each role's last conversation is also kept in the repository's
  Git directory (`.git/herdr-crew-sessions.json`, never in `git status`), so it survives
  closing the space or losing the terminals. When there is a conversation to resume, `up`
  asks whether to resume them or start new ones (`--resume` or `--new` answer without
  asking; with no terminal to ask in, such as the dialog, it resumes). A resumed role gets
  its tab back with its conversation and no `start_message`; one whose conversation cannot be
  resumed starts a new one there. A role whose configured agent changed starts anew.

The "Crew" dialog in the app does the same without a terminal:

```sh
herdr-crew app-install     # writes ~/.config/herdr-app/mods/herdr-crew/ ($HERDR_APP_HOME)
```

Open the dialog from the command palette ("Crew: open the crew dialog"), with the app command
`mod.open herdr-crew`, or bind a key to it in
`~/.config/herdr-app/keys.json`:

```json
"global": { "ctrl-shift-u": { "command": "mod.open", "args": { "name": "herdr-crew" } } }
```

The dialog shows each role's verdict for the focused terminal's folder. "Bring the crew up"
runs `herdr-crew up` there. The mod runs the binary that installed it, so run `app-install`
again after moving herdr-crew. `app-uninstall` removes it.

`herdr-crew check` reports the host it would use. The design and the measured behaviour are
in [docs/herdr-core.md](docs/herdr-core.md).

## Configure a crew

```sh
herdr-crew init
```

The wizard asks for a project name, a workflow, the agent (`claude`, `codex`, `pi` or `agy`), a topology (`tabs` or `tree` for multi-role Codex crews), a model profile, worktree/isolation settings, generated-file ignore rules and where the crew keeps its operational memory (`json`, the default `.herdr/status.json` board, or `wiki`, the out-of-repo [operational memory](#operational-memory-llmwiki); `--memory json|wiki` answers it). It previews the complete configuration before saving. In a terminal it opens a full-screen wizard (arrow keys or numbers to choose, Enter to continue, Esc to go back) that shows each role's model and effort as you pick a profile; command-line flags prefill its answers. `--no-tui` keeps the line-by-line questions, which also run whenever input is not a terminal. It does not overwrite an existing `crew.toml`, start sessions, create worktrees or fetch remote branches. Cancellation and `--dry-run` leave the project unchanged.

| Preset | Agent sessions | Use it for |
| --- | --- | --- |
| `solo` (default) | One developer | Focused fixes and sequential implementation |
| `review` | Lead, developer, reviewer | Explicit review and acceptance of a delivery |
| `parallel` | Lead, two developers, reviewer | Independent components with agreed interfaces |
| `research` | Lead, two researchers | Competing hypotheses and evidence before implementation |

These presets are practical starting points, informed by [workflow research and role guidelines](docs/workflows.md). Each prompt defines ownership, evidence to deliver, review and integration. The first role writes the board. All base roles start with `up`; prompts tell them to wait for an explicit task. Communication and task assignment remain part of your team's process.

### Models and effort per role

Each role can run its own model and effort. `init` writes them from a profile, by what each role does:

| `--models` | Lead / solo | Developers | Reviewer | Researchers |
| --- | --- | --- | --- | --- |
| `inherit` | agent default | agent default | agent default | agent default |
| `economy` | sonnet · high | sonnet · medium | opus · medium | haiku · medium |
| `balanced` (default) | opus · high | sonnet · high | opus · high | sonnet · medium |
| `quality` | fable · high | opus · xhigh | fable · high | opus · high |

Claude Code names are shown; Codex roles get `gpt-6.2-astra`, `gpt-6.2-sol` or `gpt-6-luna`, `agy` roles get `gemini-4-argon`, `gemini-4-neon`, `gemini-4-hydrogen` or `gemini-3.8-flash`, and pi roles keep their provider's model and get only the thinking level. The reasoning behind these choices and when a change takes effect are in [models and effort](docs/models.md).

Change them later with `herdr-crew config`, a terminal editor for the agent, model and effort of the defaults and of each role (and of each native subagent in a Codex tree crew). `p` applies a profile to every role, `Del` returns a value to its default, `s` saves. Edits are validated before they apply, and saving keeps the file's comments and formatting.

Use `--yes` for non-interactive setup. Preview a parallel crew with:

```sh
herdr-crew init --preset parallel --name payments --base origin/main --yes --dry-run
```

Remove `--dry-run` to save it. `--name` sets the workspace label and role prefix: 1–21 characters, starting with a lowercase letter, followed by lowercase letters, digits, `_` or `-`. Choose a prefix unique among your projects; the default comes from the repository directory.

`review` normally isolates both developer and reviewer in worktrees; `parallel` always does. The wizard suggests a locally known default branch, such as `origin/HEAD` or `origin/main`, rather than the current feature branch's upstream, because the base is saved in `crew.toml`. `--base REMOTE/BRANCH` must name a configured remote and a valid branch. A branch that is not fetched locally gets a warning, and the wizard asks before keeping it; ensure that branch exists on the remote before starting sessions. No local changes are copied into new worktrees. Without a remote, use `solo`, `research`, or shared-checkout review:

```sh
herdr-crew init --preset review --shared-checkout --yes
```

Generated board files, prompts and optional `.worktrees/` entries are appended to `.gitignore`, preserving its contents. Rules that a shared `.gitignore` already decides, such as an existing `.herdr/` or a deliberate negation, are not appended again. If existing rules ignore `.herdr/crew.toml`, `init` warns, since the crew would not be versioned. Use `--no-ignore` to manage those rules yourself. `.herdr/crew.toml` remains versionable. Calls from subdirectories or worktrees configure the main checkout; `--root DIR` selects another project. Submodules and main checkouts with separate Git metadata are supported. If a linked worktree's main checkout cannot be identified safely, run setup from the main checkout instead.

## Usage

```text
herdr-crew [--root DIR] <command>
  init [--preset solo|review|parallel|research] [--name NAME] [--agent claude|codex|pi|agy]
       [--topology tabs|tree] [--models inherit|economy|balanced|quality]
       [--base REMOTE/BRANCH] [--shared-checkout] [--no-ignore] [--memory json|wiki]
       [--no-tui] [--yes] [--dry-run]
                                 configure a crew with the setup wizard
  config                         edit each role's agent, model and effort in a terminal UI
  up [--agent claude|codex|pi|agy] [--no-attach] [--dry-run] [--resume|--new]
     [--preset ...] [--topology tabs|tree] [--models ...] [--name NAME]
     [--base REMOTE/BRANCH] [--shared-checkout] [--no-ignore] [--memory json|wiki]
     [--no-tui] [--yes]
                                 start sessions; without a crew.toml, set one up first
                                 (setup options as for init); --agent on an existing
                                 crew saves a new default agent; on herdr-core, with
                                 a previous crew session, asks whether to resume each
                                 role's conversation (--resume) or start new ones (--new)
  add <role>                     add an extra instance of a role with extra = true
  close <name>                   close the tab of an extra instance (keeps its worktree)
  send <session>                 send the message on stdin to another crew session
  send --check <session>         check the crew delivery route without sending
  board [--file PATH] [--once] [--interval S]
                                 draw the status board
  mem path                       print the project's out-of-repo operational memory directory
  mem init                       initialize or refresh SCHEMA.md and seed operational memory
  mem lint                       validate now.md, index.md orphans, wikilinks and log.md
  mem index                      print Layer 1 operational memory index (index.md)
  mem timeline [--limit N]       print Layer 2 recent log.md entries (default 20)
  mem search <query>             search operational memory pages
  mem show <page>                show a single operational memory page
  mem mcp [--write]              run a zero-daemon stdio MCP server for operational memory
                                 (read-only unless --write; give --write to the board writer)
  codex-install                  install the crew hook; review it in Codex /hooks
  codex-uninstall                remove only the crew hook
  codex-list                     list saved role bindings and Codex session IDs
  codex-peers                    JSON candidates from current Codex role bindings
  codex-resume <binding>          recover a saved Codex session in its role tab
  pi-install                     install the crew pi extension that keeps role prompts
  pi-uninstall                   remove only the crew pi extension
  agy-install                    install the crew agy SessionStart hook that delivers role prompts
  agy-uninstall                  remove only the crew agy hook
  app-install                    install the Herdr app mod Crew (herdr-core, experimental)
  app-uninstall                  remove only the crew's Herdr app mod
  check                          validate the configuration and the dependencies
  startup                        herdr's startup hook: bring up or repair the projects in herdr
```

- **`cd repo && herdr`.** With no herdr server running, herdr may open an initial workspace in the repository, which the startup hook brings up. On a restore, the hook repairs only existing project workspaces: it relaunches no role and does not recreate a tab you closed. If herdr ignores the launch directory because it restored a different workspace, or if it attaches to an already-running server, use the `herdr-crew.up` action or the binary's `up` command as described above. `startup` writes to the plugin log (`herdr plugin log list --plugin herdr-crew`) and notifies when adoption fails.
- **Where the project is.** The project root is the main checkout of the git repository around the current directory, or around `--root`, even when called from a worktree.
- **Workspace ownership.** A matching workspace label must be unique. Its first pane and every crew-labelled pane must resolve to this project's main Git checkout, including linked worktrees. If that cannot be verified, the command stops before changing tabs or files. Rename a colliding workspace or restore the pane's project directory before retrying. Other tabs are left alone.
- **The `herdr-crew.up` action.** It works on the workspace you have focused in herdr.
- **Starting the server.** From a plain terminal, `up` starts a herdr server if none is running and then opens herdr. Pass `--no-attach` to skip opening it.
- **`up` without a configuration** runs the setup wizard on a terminal, or the defaults with `--yes`, then starts the new crew. Setup options with an existing `crew.toml` are a usage error (exit 2): edit the file instead. `up --dry-run` without a configuration previews the setup and writes nothing.
- **`--dry-run`** prints each role's verdict and the steps `up` would take, without doing anything.
- **`send <session>`** reads a message on stdin and frames it as coming from the calling session (from `HERDR_PANE_ID`). It queues native Codex messages when the CLI and live crew binding support them, and otherwise types into the recipient's terminal. It refuses blocked recipients (exit 76), repeated or bursty sends (exit 75) and permission-denied host connections (exit 77). Use **`send --check <session>`** to inspect the route without submitting a message. [Messaging reference](docs/messaging.md)
- **One command at a time.** `up`, `add` and `close` on the same project wait for each other (up to two minutes) instead of racing; the startup hook leaves a project another command is changing to that command. The lock is released automatically, even after a crash.

**No-parameter actions.** herdr actions take no parameters, so `add` and `close` are not actions. There is also a trap: an action invoked with `herdr plugin action invoke` acts on whichever workspace is focused, not on the caller's. So agents and scripts run the binary directly: `{{LAUNCHER}} up` or `{{LAUNCHER}} add <role>` in a prompt (see `{{LAUNCHER}}` below), never `plugin action invoke`.

## `.herdr/crew.toml`

```toml
version = 1

# Optional: appended to every role's prompt, after a blank line.
common_prompt = '''
The status board is {{STATUS}} (format in {{SCHEMA}}); only globex-lead writes it.
'''

# Optional: the first message of each new conversation. Without one, a role nobody has written
# to yet has no saved conversation and a herdr restart cannot resume it.
start_message = '''Confirm your role in one line and wait for instructions from globex-lead.'''

[workspace]
label = "globex"                  # the herdr workspace label

[board]
tab = "globex-status"             # the board tab's label
file = ".herdr/status.json"       # relative to the root (default)
writer = "globex-lead"            # the only role that writes the board

[worktrees]                       # only needed if a role has worktree = true
dir = ".worktrees"                # relative to the root; ignore it in git
base = "origin/main"              # fetched, then `git worktree add --detach` on it

[[roles]]                         # tab order and board order
name = "globex-lead"
prompt = '''
You are {{NAME}}, the lead, in {{REPO}}. When more hands are needed, and only after the user
agrees, run: {{LAUNCHER}} add globex-dev
'''

[[roles]]
name = "globex-dev"
prompt = '''
You are {{NAME}}, a developer working in your own worktree.
'''
worktree = true                   # works in .worktrees/globex-dev
extra = true                      # allows globex-dev-2, globex-dev-3…
```

**Keys:**

| Key                | Required         | Meaning                                                                                                                                                                                             |
| ------------------ | ---------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `kind`             | no               | Project agent default: `claude`, `codex`, `pi` or `agy`; absent means Claude. |
| `codex_tree`       | no               | `true` for single-coordinator Codex native subagent tree mode (requires 1 Codex role without `worktree` or `extra`). `experimental_codex_tree` is accepted as a legacy alias. |
| `agy_tree`         | no               | `true` for single-coordinator `agy` native subagent tree mode (requires 1 `agy` role without `worktree` or `extra`). `experimental_agy_tree` is accepted as a legacy alias. |
| `claude`           | no               | Typed defaults for Claude Code roles, described above. |
| `codex`            | no               | Typed defaults for Codex roles, described above. |
| `pi`               | no               | Typed defaults for pi roles, described above. |
| `agy`              | no               | Typed defaults for `agy` roles, described above. |
| `roles[].kind`     | no               | Overrides the project agent default. |
| `roles[].claude`   | no               | Overrides individual Claude defaults; used when the role runs Claude. |
| `roles[].codex`    | no               | Overrides individual Codex defaults; used when the role runs Codex. |
| `roles[].pi`       | no               | Overrides individual pi defaults; used when the role runs pi. |
| `roles[].agy`      | no               | Overrides individual `agy` defaults; used when the role runs `agy`. |
| `version`          | yes              | Always `1`.                                                                                                                                                                                         |
| `common_prompt`    | no               | Text appended to every role's prompt.                                                                                                                                                               |
| `start_message`    | no               | The first message of each new conversation, one line of at most 200 bytes. Sent only when a tab is created (`up`, the startup hook's first bring-up, `add`), never on a resume or a repair. It costs one request per role on every fresh start, so it should not ask for changes to the tree. |
| `workspace.label`  | yes              | The workspace label; `up` only touches the workspace with this label.                                                                                                                              |
| `board.tab`        | yes              | The board tab's label; must differ from every role name.                                                                                                                                           |
| `board.file`       | no               | The board file, relative to the root. Default `.herdr/status.json`.                                                                                                                                 |
| `board.writer`     | yes              | The role that writes the board; must be one of `roles`.                                                                                                                                            |
| `memory.mode`      | no               | `"json"` (default, `.herdr/status.json`) or `"wiki"` for out-of-repo operational `llmwiki` memory (`now.md`, `index.md`, `log.md`, `tasks/`, `decisions/`, `notes/`).                              |
| `worktrees.dir`    | with worktrees   | Where role worktrees live, relative to the root.                                                                                                                                                    |
| `worktrees.base`   | with worktrees   | `remote/branch` that new worktrees start from, detached.                                                                                                                                            |
| `roles[].name`     | yes              | The tab label and the agent name: `[a-z][a-z0-9_-]{0,31}`, at most 29 characters with `extra`. Prefix names with the project's so they don't clash with other projects' agents, which are global in herdr. |
| `roles[].prompt`   | yes              | The role's prompt.                                                                                                                                                                                 |
| `roles[].worktree` | no               | `true` to work in `<worktrees.dir>/<name>`.                                                                                                                                                         |
| `roles[].extra`    | no               | `true` to allow `add` and `close` of `<name>-N` instances.                                                                                                                                          |
| `roles[].start_message` | no          | Replaces `start_message` for this role; `""` means none.                                                                                                                                            |

**Prompts.**

- A session's prompt is its role's `prompt`, then `common_prompt`, with these placeholders replaced:

  | Placeholder         | Value                                   |
  | ------------------- | --------------------------------------- |
  | `{{NAME}}`          | the session name, such as `globex-dev-2` |
  | `{{REPO}}`          | the root                                |
  | `{{STATUS}}`        | `board.file` (or `<memory_dir>/now.md` when `memory.mode = "wiki"`) |
  | `{{SCHEMA}}`        | `.herdr/status.schema.json` (or `<memory_dir>/SCHEMA.md` when `memory.mode = "wiki"`) |
  | `{{MEMORY}}`        | the out-of-repo operational memory directory (`<memory_dir>`) |
  | `{{MEMORY_SCHEMA}}` | `<memory_dir>/SCHEMA.md`                |
  | `{{LAUNCHER}}`      | the binary's absolute path              |
  | `{{PEERS}}`         | how this session reaches each other role, from its own kind and sandbox (see [messaging](docs/messaging.md)) |

- The result is written to `.herdr/prompts/<name>.txt`. Claude receives it with `--append-system-prompt-file`; Codex receives a saved copy through the crew hook as additional developer context; pi receives it through the crew pi extension, which appends it to the system prompt; `agy` receives it through the crew `SessionStart` hook as a persisted `systemMessage`.
- Use literal strings (`'''…'''`): they keep backslashes as written. Basic strings (`"""…"""`) are accepted too.

**Validation.** Unknown keys and unknown placeholders are errors, and every error is reported at once with its line and column:

```text
herdr-crew: /path/to/repo/.herdr/crew.toml:22:9: roles[0].prompt: unknown placeholder {{LAUNCH}}
```

Add the generated files to `.gitignore`:

```gitignore
/.herdr/status.json
/.herdr/status.json.tmp
/.herdr/.herdr-crew-*.tmp
/.herdr/status.schema.json
/.herdr/prompts/
/.herdr/codex/
```

`board.file` and `worktrees.dir` must name paths inside the project: absolute paths,
`..` and `.git` components are rejected. The configuration and generated-file
locations must not be symlinks, including their parent directories inside the
checkout. The CLI replaces generated files through exclusive temporary files;
it does not use an existing `<file>.tmp`. Existing role directories are reused
only when Git lists them as exact worktrees of this repository, their checkout and
shared metadata agree, and their private metadata points back to the same checkout.
Invalid or stale worktrees stop `up` and `add` before
starting the server or creating tabs; repair them with Git before retrying.

## The status board

The coordinating role (`board.writer`) keeps `.herdr/status.json` up to date, writing it atomically (to a `.tmp` file, then renaming). `up` generates `.herdr/status.schema.json` from `crew.toml`, and the descriptions in that schema tell the writer what each field means. If the file is missing, `up` seeds it.

```json
{
  "$schema": "status.schema.json",
  "version": 1,
  "updatedAt": "2026-09-25T10:40:00-03:00",
  "updatedBy": "globex-lead",
  "sessions": [
    {
      "role": "globex-lead",
      "state": "working",
      "now": "Planning the next step",
      "next": ["Review globex-dev's change"]
    },
    {
      "role": "globex-dev-2",
      "state": "waiting",
      "now": "Waiting for review",
      "next": [],
      "note": "Blocked on the fixture question",
      "updatedAt": "2026-09-25T10:30:00-03:00"
    }
  ],
  "owner": {
    "urgent": [],
    "beforeMain": ["Approve the release notes"],
    "optional": []
  },
  "recent": [{ "at": "2026-09-25T10:15:00-03:00", "text": "globex-dev pushed the fix" }]
}
```

The fields follow these rules:

- **Each session** needs `role`, `state`, `now` and `next` (a list, possibly empty); `note` and `updatedAt` are optional.
- **`state`** is `working`, `waiting`, `idle` or `blocked`.
- **`role`** is a role name, or `<extra role>-N` with N ≥ 2. Each role appears at most once.
- **`updatedBy`** must be `board.writer`.
- **Dates** are RFC 3339 with an offset.
- **Sessions** are drawn in `roles` order, each extra instance after its base role.
- **`owner`** lists what the sessions are waiting on from the user; the board shows it as "Waiting on you".

When the file is missing, has invalid JSON or does not match the schema, the board shows why instead of the content. Keys: `q`/`Esc` quit, `r` redraws.

## Operational memory (llmwiki)

For crews that need durable multi-session context without cluttering the Git working tree, `herdr-crew` supports an opt-in, out-of-repo Markdown operational wiki (`llmwiki`) that replaces `.herdr/status.json` for that project.

### Enabling it

Choose `wiki` at the setup wizard's **Memory** step (or pass `--memory wiki` to `init` or a first-time `up`), or add `[memory]` to an existing `.herdr/crew.toml`:

```toml
[memory]
mode = "wiki"
```

When `[memory]` is omitted or `mode = "json"`, legacy `.herdr/status.json` behavior is preserved unchanged.

### Out-of-repo location and layout

Operational memory is stored outside the repository at:

```text
$XDG_DATA_HOME/herdr-crew/memory/<slug>-<hash>/
```

If `XDG_DATA_HOME` is unset (or relative), it falls back to `~/.local/share/herdr-crew/memory/<slug>-<hash>/`. Set `CREW_MEMORY_DIR` to an absolute path to override the base directory; a relative value is an error. With neither `HOME` nor `CREW_MEMORY_DIR` there is no fallback. The `<slug>-<hash>` folder is derived from the canonical main Git checkout path.

The first `herdr-crew up` (not `--dry-run`), `herdr-crew mem init` or herdr adopting the project's fresh workspace records the chosen directory, once it is initialized, in `herdr-crew-memory-dir` in the repository's common Git directory (`.git/`). Every later command, every linked worktree and herdr's `startup` hook (which runs with the herdr server's environment) then use that directory, whatever their `XDG_DATA_HOME`, `CREW_MEMORY_DIR` or working directory. A moved repository keeps its memory; a copy of a checkout that still exists gets a fresh one. `CREW_MEMORY_DIR` does not override an existing pin (`up`, `check` and `mem` warn when it disagrees); delete `.git/herdr-crew-memory-dir` to choose again. Initialization refuses a directory that belongs to another checkout (see its `project.json`) or that herdr-crew did not create.

The directory holds:

- `project.json` — machine metadata linking the directory back to the main checkout
- `SCHEMA.md` — generated contract refreshed by `herdr-crew up` and `herdr-crew mem init`
- `now.md` — live status board (YAML frontmatter parsed by `herdr-crew board`) plus short working notes
- `index.md` — Layer 1 catalog linking active tasks, decisions, and notes
- `log.md` — Layer 2 activity log, newest entry first
- `.lock` — herdr-crew's write lock (serializes its own writes; agents editing files directly are not serialized)
- `tasks/` — per-task operational pages (objective, acceptance, provenance, validation, blockers)
- `decisions/` — architectural and workflow decisions with rationale
- `notes/` — bounded investigation notes and environment facts

### Replacing `status.json`

In `memory.mode = "wiki"`, `up` initializes `<memory_dir>` instead of creating `.herdr/status.json` and `.herdr/status.schema.json`, automatically passes `--add-dir <memory_dir>` to `claude`, `codex`, and `agy` roles, and resolves `{{STATUS}}` to `<memory_dir>/now.md` and `{{SCHEMA}}` to `<memory_dir>/SCHEMA.md`.

`now.md` uses YAML frontmatter validated with the exact same schema rules as `status.json`:

```markdown
---
version: 1
updatedAt: 2026-11-26T09:10:00-03:00
updatedBy: globex-lead
sessions:
  - role: globex-lead
    state: working
    now: "Coordinating review for PR #42"
    next:
      - Merge after CI passes
owner:
  urgent: []
  beforeMain:
    - Approve release notes
  optional: []
---

# globex — Current State

See [[index]] for the memory catalog and [[log]] for recent activity.
```

New entries go directly below the `log.md` title, newest first, with RFC 3339 headings (`## [YYYY-MM-DDTHH:MM:SS±HH:MM] <type> | <title>`). The legacy local form `## [YYYY-MM-DD HH:MM] <type> | <title>` is still read, in the reader's time zone. When `recent` is omitted or empty in `now.md`, `herdr-crew board` automatically populates the **Recent** box with the 5 newest entries from `log.md`.

If herdr restores a session and initializing the memory directory fails, `startup` logs a warning and still repairs the board; if the directory cannot be resolved at all (for example a malformed pin), the board's path is unknown, so `startup` logs a warning and leaves the project to `herdr-crew up`. A restore of a project that has no pin yet creates no memory directory. When herdr adopts a fresh workspace, `startup` initializes and pins the directory like `up`, and a memory problem stops the bring-up. `{{MEMORY}}` and `{{MEMORY_SCHEMA}}` are a configuration error outside wiki mode, and `herdr-crew mem` refuses to run in json mode.

### Interactive wiki board views

When `herdr-crew board` opens a `.md` wiki board (`now.md`), it renders a top tab bar with three live-reloading views (**Status**, **Index**, and **Log**):

- **`1` / `2` / `3`**, **`Tab` / `Shift+Tab`**, or **`←` / `→`** — switch between **[1] Status**, **[2] Index**, and **[3] Log**
- **`↑` / `↓`** or **`j` / `k`** — select an entry in **Index**, or scroll in **Log** and page previews
- **`Enter`** — open a scrollable full-page Markdown preview of the selected entry in **Index**
- **`PgUp` / `PgDn`** — scroll by page in **Log** and page previews
- **`Esc` / `Backspace`** — close the open page preview in **Index** (`Esc` quits when no preview is open)
- **`r`** — force reload; **`q` / `Ctrl-C`** — quit

External edits to `now.md`, `index.md`, `log.md`, or the currently open preview page refresh automatically. `herdr-crew board --once` draws the **Status** view once to stdout.

### CLI progressive disclosure and lint

Agents and operators can query and validate operational memory progressively without loading every page into context:

```sh
herdr-crew mem path                  # print <memory_dir>
herdr-crew mem init                  # create/refresh SCHEMA.md and seed missing files
herdr-crew mem lint                  # validate now.md, index.md orphans, [[wikilinks]], and log.md
herdr-crew mem index                 # Layer 1: print index.md catalog
herdr-crew mem timeline --limit 5    # Layer 2: print newest log.md entries
herdr-crew mem search "frontmatter"  # search across pages (skips SCHEMA.md)
herdr-crew mem show tasks/issue-36   # Layer 3: print a single page safely
```

### Zero-daemon `stdio` MCP server (`herdr-crew mem mcp`)

`herdr-crew mem mcp` exposes the project's operational memory over newline-delimited JSON-RPC 2.0 on `stdio` with no background daemon:

- **`mem_search`** *(read)* — case-insensitive search across operational memory pages (skipping `SCHEMA.md`)
- **`mem_timeline`** *(read)* — read newest `log.md` entries, or entries centered around an `around` match
- **`mem_get`** *(read)* — read a single page safely (rejects path traversal and symlinks)
- **`mem_status_update`** *(write)* — validates against the board schema and atomically rewrites `now.md`; keeps the Markdown body when `focus` is omitted (even when the existing YAML is invalid) and clears it for `focus: ""`; writes `recent` only when given one, so by default the board's Recent box follows `log.md`; never mutates `now.md` on validation failure
- **`mem_upsert`** *(write)* — atomically creates or updates a page under `tasks/`, `decisions/`, or `notes/`, idempotently updates `index.md`, optionally prepends a timestamped entry to `log.md`, and runs `mem lint`

The server is read-only by default: it advertises and allows only the three read tools (`mem_search`, `mem_timeline`, `mem_get`), rejects write calls, and never creates or modifies files. Start it with `--write` for the board writer only (`--read-only` is accepted as the explicit default; both together are a usage error). This is a guardrail against accidental writes, not access control: any agent can pass `--write`, and every role can edit the directory through `--add-dir`.

Example MCP client configuration for the writer:

```json
{
  "mcpServers": {
    "herdr-crew-memory": {
      "command": "herdr-crew",
      "args": ["--root", "/path/to/repo", "mem", "mcp", "--write"]
    }
  }
}
```

For other roles, leave out `"--write"`:

```json
{
  "mcpServers": {
    "herdr-crew-memory": {
      "command": "herdr-crew",
      "args": ["--root", "/path/to/repo", "mem", "mcp"]
    }
  }
}
```

### Migrating from `.herdr/status.json`

1. Add `[memory]` with `mode = "wiki"` to `.herdr/crew.toml` (`{{STATUS}}` and `{{SCHEMA}}` automatically switch to `<memory_dir>/now.md` and `<memory_dir>/SCHEMA.md`).
2. Run `herdr-crew mem init`, restart the board tab (`q` then `herdr-crew up`) so the board watches `<memory_dir>/now.md`, and optionally remove the old unversioned `.herdr/status.json`, `.herdr/status.json.tmp`, and `.herdr/status.schema.json`.
3. Already-running agent sessions keep the prompt and `--add-dir` flags they started with; restart those sessions (or connect `herdr-crew mem mcp`) so they pick up the out-of-repo memory directory.

Upgrading from 0.13.0: memory created by 0.13.0 keeps its directory, and the next `herdr-crew up` or `herdr-crew mem init` pins it. Add `--write` to the writer's `mem mcp` configuration, since the server is now read-only by default.

## Development

See [CONTRIBUTING.md](CONTRIBUTING.md) for how to propose changes, the checks to run and pull request expectations.

```sh
cargo fmt --check
cargo clippy --locked -- -D warnings
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
sh scripts/build.sh
```

**Board snapshots.** Board drawings are compared with `tests/snapshots/`; `UPDATE_SNAPSHOTS=1 cargo test` rewrites them.

**Setup tests.** `tests/init.rs` checks each preset, previews, cancellation, existing files, ignore updates and configuration from a worktree using temporary Git repositories. Setup never starts herdr or agents.

**Isolation tests.** `tests/isolation.rs` uses temporary Git repositories and an
offline herdr stub to check workspace collisions, unsafe paths, symlinks, hardlinks
and invalid worktrees. File-writing unit tests also cover replacing a parent
directory during a write and cleanup after failure. These run in the normal suite.

**Execution tests.** `tests/execution.rs` uses the stateful simulator in
`tests/support/herdr.sh`, real temporary Git repositories and a local bare remote.
It checks complete startup, repeated `up`, extra instances, prompt and message
arguments, cold server startup, partial failures and recovery, and startup adoption
and restore. The simulator records each argument separately and never executes
agents or pane commands. These tests run with `cargo test --locked`, including
Linux and macOS CI, without installing herdr or Claude or accessing the network.

**Real-herdr test.** `tests/real_herdr.rs` is ignored by default. It runs against a real herdr with its XDG directories in a short temporary directory. It starts its own `herdr --session crewtest` server there, uses `cat` instead of `claude`, and removes everything when it ends:

```sh
CREW_REAL_HERDR=1 cargo test --test real_herdr -- --ignored --nocapture
```

**Launcher tests.** `tests/launcher.rs` checks install prefixes, checkout relocation, registry changes, argument forwarding and removal with temporary tools. Its optional real-herdr test checks the offline registry without starting a server:

```sh
CREW_REAL_HERDR=1 cargo test --locked --test launcher -- --ignored
```

The real-herdr tests clear inherited `HERDR_*` and `CLAUDE*` variables and use temporary configuration. The session test also checks its socket location before starting agents; neither modifies the user's herdr configuration.

`.github/workflows/real-herdr.yml` runs both integrations weekly and on manual
dispatch on Linux and macOS. It downloads herdr 0.9.3 into the runner's temporary
directory and checks its pinned SHA-256 digest. Upgrade the version and the asset
digests together when changing the tested host version. The basic lifecycle test uses a simulated Codex and verifies exact hook context, native-hook coexistence, persisted custom recovery, and options/instructions after an isolated server restart:

```sh
CREW_REAL_HERDR=1 cargo test --locked --test codex_herdr -- --ignored --nocapture
```

With Codex 0.163.0+ installed, the native queue integration starts two real Codex TUIs with `--no-daemon` in its own Herdr session and uses a local mock provider. It verifies distinct role contexts, multiline delivery by UUID in both directions, queueing while the recipient works, and delivery to the same conversations after a Herdr restart:

```sh
CREW_REAL_HERDR=1 CREW_REAL_CODEX=1 cargo test --locked --test codex_herdr native_codex_queue -- --ignored --nocapture
```

The scheduled integration pins Codex 0.163.0 and includes this test on Linux and macOS.

A separate opt-in test uses the installed Codex 0.160.1+ CLI, a temporary Codex home and a local mock Responses provider to verify that a large crew hook output reaches the outgoing request as developer guidance while built-in instructions remain intact:

```sh
CREW_REAL_CODEX=1 cargo test --locked --test execution real_codex_sends -- --ignored --nocapture
```

It trusts only the exact hook the test itself installs in its temporary home. It uses no real credentials or external model. Normal tests exercise both agents, mixed crews, option inheritance, hook trust, context ownership, clear/compact, renamed panes, deleted snapshots, native message routing and configured recovery. Hook/RPC tests bind temporary Unix sockets.

## License

[MIT](LICENSE). herdr-crew is an independent project, not affiliated with herdr, Anthropic or OpenAI.
