# Changelog

All notable changes to herdr-crew. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/). Before 1.0, a minor version may change
behavior; such changes are listed under **Changed**.

herdr-crew is experimental: configurations, commands and the board format may still
change between minor versions.

## [Unreleased]

## [0.17.0] - 2026-12-09

### Added

- herdr-core: `up` can resume a previous crew after its terminals are gone (space closed, core
  that lost them). Each role's last conversation (Claude and pi session id, agy conversation,
  Codex binding) is kept in the repository's Git directory
  (`.git/herdr-crew-sessions.json`, never in `git status`), and `up` creates the missing tab
  and resumes it there. On a terminal, `up` asks whether to resume or start new
  conversations; `up --resume` and `up --new` answer without asking. A dry run, the app's
  "Crew" dialog and runs without a terminal resume.

### Changed

- herdr-core: a new crew joins the Herdr app space `up` is launched from (the "Crew" dialog
  uses the focused space) instead of always making its own, so its tabs appear in that space
  in the app and in wooloo. The space keeps its name, and its other tabs stay before the
  crew's. Crew terminals now carry a `crew.project` label, which finds the crew from any
  space; crews made by earlier versions are still found in their own space.

### Security

- Updated `serde_json` to `1.0.157` (RUSTSEC-2026-0649, RUSTSEC-2026-0650,
  RUSTSEC-2026-0659) and `serde` to `1.0.230`, replacing yanked `1.0.229`.

## [0.16.1] - 2026-11-30

### Changed

- Declared minimum supported Rust version (`rust-version = "1.89"`) in `Cargo.toml`, verified
  in CI alongside `cargo-deny` license, ban, and source checks (`deny.toml`).
- Updated `toml_edit` in `Cargo.lock` from `0.25.15+spec-1.1.0` to `0.25.17+spec-1.1.0`.
- Updated `SECURITY.md`, `CONTRIBUTING.md`, `README.md`, and issue/PR templates for `0.16`
  (including `pi`, `agy`, `herdr-core`, and operational wiki memory), and added
  `CODE_OF_CONDUCT.md`.

### Fixed

- Hardened GitHub Actions workflows with commit-SHA pinning, explicit read-only
  `permissions`, `persist-credentials: false`, build caching, PR concurrency cancellation,
  timeouts, and a `v*` release verification workflow.
- Upgraded the real-Herdr integration workflow to `herdr 0.9.5` and stabilized the real Codex
  integration harnesses on `herdr 0.9.5` and Linux.

## [0.16.0] - 2026-11-27

### Added

- Setup (`init` and first-time `up`) asks where the crew keeps its operational memory: `json`
  (the `.herdr/status.json` board, default) or `wiki` (the out-of-repo Markdown memory),
  writing `[memory] mode = "wiki"` for the latter. `--memory json|wiki` answers it; `--yes`
  keeps `json`.

## [0.15.0] - 2026-11-27

### Added

- Codex tree crews (`codex_tree = true`) can give each native subagent its own model and
  reasoning effort in `[[codex_workers]]`; the coordinator passes them to `spawn_agent`
  (a worker that sets one gets the coordinator's value for the other). `init` and first-time
  `up` now list the subagents next to the lead (the wizard showed only the lead) and write one
  entry per manifest worker; `herdr-crew config` shows them as editable rows. Profiles set only
  the coordinator, so subagents keep inheriting its model unless you set theirs: passing
  `model`/`reasoning_effort` to `spawn_agent` was verified with Codex 0.172.0 only.

### Fixed

- `herdr-crew config` on a tree crew explains why an agent change is refused (re-run `init`
  instead) rather than showing only the validation error.

## [0.14.2] - 2026-11-26

### Fixed

- Wiki memory: when two processes with different environments pin the memory directory at
  the same time, the loser removes the directory it had just created, as long as nothing used it.

## [0.14.1] - 2026-11-26

### Fixed

- Wiki memory: the first `up`, `mem init` or `startup` adoption no longer fails when the Git
  directory is on a filesystem without hard links; the memory pin is then created directly.

## [0.14.0] - 2026-11-26

### Changed

- Wiki memory (`[memory] mode = "wiki"`): the first `up`, `mem init` or `startup` adoption
  records the memory directory, once it is initialized, in `herdr-crew-memory-dir` in the repository's common Git directory, and every later
  command, linked worktree and the `startup` hook use it whatever their environment, so `up` in
  the user's shell and `startup` in the herdr server's environment can no longer pick different
  directories. `CREW_MEMORY_DIR` no longer overrides an existing pin (commands warn when it
  disagrees; delete the pin to choose again), a relative `CREW_MEMORY_DIR` is now an error
  instead of being resolved against the working directory, and the `/tmp/herdr-crew-memory`
  fallback is gone. Memory created by 0.13.0 keeps its directory and is pinned on the next `up`.
- `herdr-crew mem mcp` is read-only by default; start the board writer's server with `--write`.
  It is a guardrail against accidental writes, not access control.
- `{{MEMORY}}` and `{{MEMORY_SCHEMA}}` are a configuration error outside wiki mode, and
  `herdr-crew mem` refuses to run in json mode.
- `log.md` is documented as newest-first with RFC 3339 headings, matching `mem_upsert`; the
  local `YYYY-MM-DD HH:MM` form is still read.

### Fixed

- `startup` no longer aborts a restore when initializing the memory directory fails: it logs a
  warning and still repairs the board. An unresolvable directory (for example a malformed pin)
  is logged and the project is left to `up`, and a restore without a pin creates no directory.
  Adoption still fails on a memory problem, since agents would use the directory. A restore
  never waits on the memory lock.
- `up --agent <kind>` works in wiki mode (it lost the resolved memory directory), and `add`
  refuses to start an instance when the directory is unresolved instead of pointing it at
  `.herdr/status.json`.
- Concurrent `mem mcp --write` servers no longer lose `index.md`/`log.md` updates: herdr-crew's
  memory writes hold a lock on `<memory_dir>/.lock`.
- `mem_status_update` accepts an optional curated `recent` list (omitted, the board keeps
  following `log.md`), and keeps the existing `now.md` body when the frontmatter is invalid
  instead of silently replacing it with the seed text.
- Memory initialization refuses a directory that belongs to another existing checkout or that
  herdr-crew did not create, and adopts the memory of a moved repository.
- The memory directory is resolved in the adapter; the pure core no longer reads environment
  variables or the disk to find it.
- `mem mcp` answers `initialize` with a supported protocol version instead of echoing any.

## [0.13.0] - 2026-11-26

### Changed

- Native Codex tree crews (`codex_tree = true`) now require Codex 0.163.0+, the version tree
  mode was tested with. `check`, `up` and `codex-resume` refuse older CLIs with a message naming
  `codex_tree`; other Codex roles keep the 0.160.1 minimum. `up` also checks the Codex version
  before resuming a Codex role, so herdr-core no longer forgets a saved session because of a
  version refusal inside the pane.
- Codex launch snapshots of tree crews record `tree: true`. herdr-crew 0.12.1 and older cannot
  read such a snapshot, so rolling the plugin back cannot resume a tree coordinator launched by
  this version.

### Fixed

- Native Codex tree crews now launch and resume the coordinator with
  `-c features.multi_agent_v2=true`, and the app-server preflight checks the same overrides.
  Codex defaults the feature to off (still in 0.172), so a crew made with
  `init --topology tree` previously started with the `multi_agent_v1` tools, and every
  `followup_task` / `list_agents` call named in the tree prompt failed. Tree snapshots written
  before this version are recognised by their prompt and also resume with the flag. A plain
  `codex resume <id>` of the coordinator still needs `features.multi_agent_v2 = true` in
  `~/.codex/config.toml`.
- The Codex 8192-byte launch bound now counts the crew's own `-c` overrides.

## [0.12.1] - 2026-11-26

### Fixed

- Codex preflight no longer passes `--add-dir <memory_dir>` (or other interactive flags) to
  `codex app-server`, so `up` and `codex-resume` no longer abort with
  `unexpected argument '--add-dir'` when `[memory] mode = "wiki"`. Interactive Codex launch and
  resume still receive `--add-dir`.
- `herdr-crew check` now preflights Codex roles with the same options `up` uses, including the
  wiki memory directory.

## [0.12.0] - 2026-11-26

### Added

- Opt-in out-of-repo operational `llmwiki` memory (`[memory] mode = "wiki"` in `.herdr/crew.toml`,
  keeping `mode = "json"` as the default for backward compatibility):
  - Stores per-project operational state outside the Git repository under
    `$XDG_DATA_HOME/herdr-crew/memory/<slug>-<hash>/` (falling back to
    `~/.local/share/herdr-crew/memory/...`, overridable via `CREW_MEMORY_DIR`), keyed by the
    canonical main checkout so linked worktrees share one operational memory with zero repo
    clutter.
  - Replaces `.herdr/status.json` and `.herdr/status.schema.json` with a generated `SCHEMA.md`,
    strict YAML frontmatter in `now.md`, a Layer-1 catalog (`index.md`), an append-only
    chronological timeline (`log.md`, feeding the board's *Recent* section), and Layer-3 pages
    under `tasks/`, `decisions/`, and `notes/`, using a zero-dependency Rust YAML frontmatter
    parser and symlink/path-traversal confinement.
  - Adds `{{MEMORY}}` and `{{MEMORY_SCHEMA}}` placeholders (mapping `{{STATUS}}` and `{{SCHEMA}}`
    to `now.md` and `SCHEMA.md` in wiki mode, including Codex hook context) and automatically
    passes `--add-dir <memory_dir>` to `claude`, `codex` (including `codex-resume` snapshots),
    and `agy`.
- Interactive wiki views in `herdr-crew board` for `.md` boards: top tab bar (`[1] Status`,
  `[2] Index` with navigable page list and scrollable Markdown preview, `[3] Log` timeline),
  preserving legacy `.json` board behavior and `board --once` output unchanged.
- Progressive-disclosure CLI (`herdr-crew mem path|init|lint|index|timeline|search|show`) and a
  zero-daemon `stdio` JSON-RPC 2.0 MCP server (`herdr-crew mem mcp [--read-only]`) exposing
  `mem_search`, `mem_timeline`, `mem_get`, `mem_status_update` (pre-write validated + atomic),
  and `mem_upsert` (idempotent `index.md` update, RFC 3339 `log.md` prepend, and lint summary).

## [0.11.0] - 2026-11-25

### Added

- First-class single-coordinator native tree mode for Antigravity CLI (`agy_tree = true`,
  keeping `experimental_agy_tree = true` as a backward-compatible alias):
  - Multi-role `agy` presets (`review`, `parallel`, `research`) in `herdr-crew init` and
    first-time `herdr-crew up` automatically configure `agy_tree = true` with a single
    coordinator tab (`<name>-lead`) and native subagent manifests (`invoke_subagent`,
    `send_message`, `manage_subagents`), requiring no `[worktrees]` section or Git remote.
  - `review` offers native isolation (`Workspace: "share"` by default, or `Workspace: "inherit"`
    via `--shared-checkout`), `parallel` defaults implementers to `Workspace: "share"`, and
    `Models` customizes `<name>-lead`. Existing or manually authored multi-tab `agy` configs
    remain supported at runtime.
- First-class native tree mode and topology choice for Codex (`codex_tree = true`, keeping
  `experimental_codex_tree = true` as a backward-compatible alias):
  - Multi-role Codex presets (`review`, `parallel`, `research`) in `herdr-crew init` and
    first-time `herdr-crew up` offer a `Topology` step (TUI and `--no-tui`) and
    `--topology tabs|tree`, defaulting to `tabs`.
  - Selecting `tree` emits `codex_tree = true` with a single `<name>-lead` coordinator and
    native worker manifests (`spawn_agent`, `followup_task`, `list_agents`) sharing the
    coordinator's checkout without `[worktrees]` or a Git remote (requires
    `features.multi_agent_v2 = true` in Codex).
- Worker-aware status board in tree mode (`agy_tree` and `codex_tree`): `.herdr/status.schema.json`
  and `herdr-crew board` now accept native subagent worker names (`[a-z][a-z0-9_-]{0,31}`) in
  `sessions[]` alongside the coordinator, ordering the coordinator first followed by workers in
  listed order without widening Herdr tab detection.

### Changed

- `herdr-crew config` refuses changing the coordinator's agent away from `agy` or `codex` while
  `agy_tree` or `codex_tree` is active, and `init`/`up` reject `--base` with tree-mode crews and
  `--topology tabs` with multi-role `agy`.

## [0.10.0] - 2026-11-25

### Added

- Per-role model and effort customization during initial setup (`herdr-crew up` on first run
  and `herdr-crew init`):
  - On the TUI setup wizard's *Models* step, press `e`, `c`, or `Tab` to focus the roles table
    and customize any role's model (from the agent's catalog, `custom…`, or `inherit`) and
    effort, with inline validation (`Del`/`Backspace` for agent default, `r` to reset to the
    profile). The fast default path (`Enter` through all steps) is unchanged.
  - Line-by-line setup (`--no-tui`) offers an optional `"Customize model or effort for any role?"`
    prompt after selecting a profile (defaulting to `no`).

### Fixed

- `agy`: preflight requires workspace trust before starting roles so `SessionStart` hooks run
  and inject role prompts, and pending role prompts are preserved across startup dialogs until
  `SessionStart` consumes them.
- Codex: peer handoff failures are diagnosed clearly, and rejected prompts are kept out of the
  repeat guard so retries are not suppressed.

## [0.9.0] - 2026-11-24

### Added

- herdr-core: Codex and agy roles run on herdr-core too.
  - Every crew terminal carries a random `crew.core` label. Hooks find their role by it,
    so `up` and a hook agree whichever session or socket reached the core.
  - agy's SessionStart hook finds its launch by that terminal and records the conversation
    in `crew.session`; `up` resumes it with `agy --conversation <id>`.
  - A Codex role's binding is keyed by its herdr-core session, space, tab and terminal. Its
    SessionStart hook records the binding token in `crew.session`, `up` resumes it by typing
    `herdr-crew codex-resume <token>` into the kept shell, and `codex-resume` checks the
    terminal's labels instead of Herdr TUI panes. `send` types into a Codex receiver's
    terminal (the native queue stays TUI-only).
  - A Codex or agy resume that exits at once is a warning with the command to retry, not an
    error: `up` clears `crew.session` and handles the other roles.
- herdr-core: with the Herdr app window open, `up` and `add` name the crew's space and its
  unnamed tabs and restore the crew's tab order (sessions in `roles` order, then the board).
  Tabs someone renamed keep their names.
- The "Crew" app mod adds "Crew: open the crew dialog" to the command palette.

### Fixed

- herdr-core: a tab whose terminal starts with variables (every Codex role) no longer exits at
  once: `hc` got `--json` after `run`'s `--`, which passed it to the shell.
- A new workspace's first tab gets the variables of the role that runs in it (a Codex role's
  `CODEX_HOME`), not those of the first role in `crew.toml`.
- `up` waits at most 5 seconds for each `herdr-app` call, so a stuck window cannot hold the
  project lock.

## [0.8.0] - 2026-11-24

### Added

- Experimental herdr-core host. Crews can run on herdr-core (`hc`) and show in the Herdr app.
  This happens when crew is run inside a herdr-core terminal (`HC_TERMINAL_ID`, as in every
  Herdr app terminal) or with `CREW_HOST=herdr-core`; `CREW_HOST=herdr` forces the TUI.
  A Herdr TUI pane opened inside an app terminal still uses the TUI.
  - `up`, `add`, `close` and `send` work for Claude Code and pi roles.
  - Codex and agy roles still need the Herdr TUI, and `up` refuses them before creating
    anything.
  - In the project's main checkout, each role and the board get a kept herdr-core terminal.
    Its labels `herdr.space` / `herdr.tab` make the Herdr app show it as a tab of the
    project's space, and its `crew.*` labels record the crew tab and agent.
  - A Claude or pi role starts with a session id chosen by crew (`--session-id`), recorded
    in `crew.session`. When the agent is lost (a crash, or a core restart that brings kept
    terminals back as shells), `up` resumes that conversation in the same terminal
    (`claude --resume <id>`, `pi --session-id <id>`). It also restarts the board viewer.
    A role that died before saving its first message starts a new conversation instead.
  - `up` stops when it cannot read the crew from herdr-core, rather than planning over an
    empty core and starting live roles again; only `--dry-run` plans that way.
  - `herdr-crew app-install` / `app-uninstall` install or remove a Herdr app mod, "Crew".
    The mod is a dialog that shows `up --dry-run`'s verdicts for the focused terminal's
    folder and brings the crew up on herdr-core, for example after a core restart. It
    writes only `$HERDR_APP_HOME/mods/herdr-crew/` (default `~/.config/herdr-app`) and
    refuses a folder it did not install.
  - See `docs/herdr-core.md`.

## [0.7.1] - 2026-11-24

### Fixed

- Agy receives the rendered role prompt once from private per-user state. Checkout files cannot supply a pending launch binding or change the prompt after launch.
- Failed agy launches clear their pending prompt so a later session in the same pane starts cleanly.
- Hook installation and preflight use the global hooks file that agy loads. Preflight accepts command handlers with an explicit or omitted type and rejects unsupported types.

## [0.7.0] - 2026-11-24

### Added

- Antigravity CLI (`agy`) support (`kind = "agy"`), with typed `[agy]` and `[roles.agy]`
  options (`model`, `effort`, `mode`, `sandbox`, `additional_dirs`), `--prompt-interactive`
  launch delivery, and `agy --conversation <id>` recovery guidance.
- `herdr-crew agy-install`, `agy-uninstall`, and `agy-hook`: manages only the named
  `"herdr-crew"` `SessionStart` hook in `~/.gemini/config/hooks.json` and injects rendered
  role prompts via one-shot per-pane bindings (`HERDR_PANE_ID`).
- `agy` model profiles and catalog entries (`gemini-4-argon`, `gemini-4-neon`,
  `gemini-4-hydrogen`, `gemini-3.8-flash`) in `init`, `config`, and `docs/models.md`.
- `experimental_agy_tree = true` single-coordinator native subagent mode (`invoke_subagent`,
  `send_message`, `manage_subagents`), documented in `docs/agy-support.md` with fixture
  `tests/fixtures/crew-agy-tree.toml`.

## [0.6.0] - 2026-11-20

### Added

- Claude roles accept `model`, `effort` and `fallback_model` in `[claude]` and
  `[roles.claude]`, passed to Claude Code as `--model`, `--effort` and `--fallback-model`.
- Model profiles (`init --models inherit|economy|balanced|quality`, default `balanced`) give
  each role a model and effort by its duty: strongest judgment for lead and review, efficient
  developers, cheaper researchers. See `docs/models.md`.
- `init` opens a full-screen setup wizard in a terminal, with live previews of each role's
  model and the generated configuration; `--no-tui` keeps the line-by-line questions.
- `herdr-crew config`: a terminal editor for the agent, model and effort of the defaults and
  of each role. Edits are validated before they apply, and saving keeps comments and
  formatting.
- Codex `reasoning_effort` accepts `ultra`.

### Changed

- `init` now writes per-role model settings (`balanced` profile) unless `--models inherit`
  is given. The line-by-line wizard asks for the profile after the agent.

## [0.5.0] - 2026-11-16

### Changed

- `up` in a project without `.herdr/crew.toml` runs the setup wizard and then starts the
  new crew, instead of failing. `up --yes` takes the defaults and accepts `init`'s setup
  options. Without a terminal, and as the `herdr-crew.up` action, it changes nothing and
  explains how to set the crew up. `init` still only creates the configuration.
- `up` opens with a line naming the crew it brings up and closes with each session's
  outcome and how to open the workspace. When it fails, it lists troubleshooting steps
  for the crew (`check`, `up --dry-run`, Codex or pi setup, worktree base, plugin log).

### Added

- Codex role instructions prefer the host's native thread messaging
  (`send_message_to_thread`) for Codex peers when it is available, after verifying the
  recipient with `read_thread`, and keep `herdr-crew send` as the fallback.
- `codex-peers` prints JSON candidates (role, thread ID and working directory) from the
  project's current Codex role bindings, for that verification.

### Security

- Update `rustix` to 1.1.6 for RUSTSEC-2026-0486 (unsound xattr functions with a
  zero-length buffer). herdr-crew does not call the affected functions.

## [0.4.2] - 2026-10-20

### Fixed

- Codex peer prompts distinguish available communication routes from effective
  runtime permissions instead of inferring channel availability from the sandbox
  setting alone. Existing saved conversation prompts are not rewritten.
- Pi provider/model validation follows effective role inheritance, and Pi 1.3's
  `max` thinking level is accepted.

### Added

- An experimental Codex tree generator creates one coordinator conversation with
  native subagents. Generated configurations use dedicated coordination prompts
  and reject worktrees, extra instances, initial messages and per-worker Codex
  overrides that cannot be preserved. Workers appear in Codex `/subagents`, not
  separate Herdr tabs. The coordinator receives final reports; direct worker tools
  depend on the runtime. This remains separate from normal `up` behavior.
- An opt-in Pi sessions experiment scopes peer messaging to explicit conversation
  UUIDs and checkouts while keeping separate Herdr tabs. The optional package is
  not installed automatically.
- Experiment documentation and isolated checks cover message delivery and restored
  conversation identities. Codex and Pi prototypes were also exercised with real
  models; the final Codex prompt corrections were checked with a controlled local
  provider.

## [0.4.1] - 2026-10-19

### Fixed

- New conversations always receive their effective coding agent's communication
  instructions, including legacy configurations without `{{PEERS}}`. The generated
  runtime block supersedes obsolete messaging instructions when switching between
  Claude, Codex and pi, while preserving project tasks and permissions. Routing is
  emitted once at the end of the prompt.
- `up` warns when a live role still runs a different agent from its configured
  selection, making clear that its existing instructions have not changed.

### Added

- Communication investigations for Codex, Claude Code and pi.dev, distinguishing
  independent crew sessions, native subagents and optional extension tools.

## [0.4.0] - 2026-10-19

### Fixed

- `init` prefers the remote default branch over a feature branch upstream,
  respects existing Git ignore decisions and rejects worktree presets without
  a remote before asking for an agent.
- The global Codex hook ignores projects and panes without a crew binding before
  contacting Herdr. Stale inherited pane IDs no longer stop unrelated Codex
  sessions on startup, resume, clear or compaction.

### Added

- `send <role>` and `{{PEERS}}` provide framed messages between crew sessions,
  with project-scoped receiver lookup, dialog checks and repeat limits.
- `up --agent claude|codex|pi` saves a new project default in `crew.toml` for
  future sessions while preserving running agents, role overrides, worktrees,
  formatting and comments. `--dry-run` previews the change. Options for inactive
  agents remain saved and validated for switching back later.
- `send <role>` uses Codex 0.163.0+'s native message queue for bound Codex
  recipients, addressing the saved UUID with the recipient's Codex home and profile.
  Slow enqueueing releases the runtime lock before waiting for Codex. It works
  with `--no-daemon`, queues behind an active turn, and preserves framing, dialog
  checks and repeat limits. Older CLIs and unbound sessions retain terminal
  delivery; native failures never retry through the terminal.
- An opt-in integration tests two real Codex roles with a local mock provider,
  including a profile-specific queue, distinct hook contexts, multiline messages,
  a busy receiver and delivery after a Herdr restart. Scheduled Linux/macOS tests
  pin Codex 0.163.0.

## [0.3.0] - 2026-10-09

### Added

- **pi support alongside Claude Code and Codex.** `kind = "pi"` per project or per
  role, with typed `[pi]` / `[roles.pi]` options (`provider`, `model`, `thinking`) that
  follow the same validation and inheritance as Codex. Roles start through herdr's native
  `agent start --kind pi`, and herdr resumes them after a restart.
- **`pi-install` / `pi-uninstall`.** One global pi extension (`herdr-crew.ts` in
  `$PI_CODING_AGENT_DIR/extensions`) keeps the role prompt with each conversation. It
  saves the prompt in the session file, names the session after the role and appends the
  prompt to pi's system prompt on every turn, so a resumed session keeps its role.
  `/new` and `/fork` carry the role over; `/resume` or `/reload` of an unrelated session
  leaves it alone. If the prompt file cannot be read, the extension stops pi instead of
  running the role without its prompt. The commands never overwrite or remove a file they
  did not write. pi roles need herdr 0.9.3+ and pi 1.1.0+
  (`@earendil-works/pi-coding-agent`), and `up` and `check` verify both and the
  installed extension before any change.
- `init --agent pi`, and `check` reports pi's version, the extension's status and pi
  prompts over the 64 KiB cap, including those of extra instances.
- `up`, `add` and `close` wait for each other on a per-project lock instead of racing,
  and the startup hook leaves a locked project to the command holding it. The lock is an
  OS file lock in the repository's Git directory, released automatically even after a crash.
- Documentation: how sessions collaborate (channels between sessions, a handoff protocol
  and a comparison with other ways to run several agents) in `docs/workflows.md`, an
  end-to-end demo in `docs/demo.md`, and the operating limits in the README's quick start.
- `CONTRIBUTING.md` and a bug report template for GitHub issues.
- Weekly Dependabot updates for crates and GitHub Actions, and a `cargo audit` workflow
  that checks `Cargo.lock` against RustSec on dependency changes and weekly.
- `SECURITY.md`: private vulnerability reporting, supported versions, and what to review
  in a project's `crew.toml` before running it.

## [0.2.0] - 2026-10-06

### Added

- **Codex support alongside Claude Code.** A crew can use Claude Code, Codex or both,
  set per project or per role with `kind`, with structured Codex options (model, profile,
  reasoning effort, sandbox, approval policy, search, additional writable directories).
  Role instructions reach Codex through an additive `SessionStart` hook that
  `codex-install` merges into `$CODEX_HOME/hooks.json` and `codex-uninstall` removes.
  `codex-list` and `codex-resume` recover saved sessions with their role settings.
  Codex roles need herdr 0.9.3+, Codex CLI 0.160.1+ and the trusted crew hook. See
  `docs/codex-support.md`.
- **Setup wizard.** `herdr-crew init` creates `.herdr/crew.toml` from the presets `solo`,
  `review`, `parallel` and `research`, previews the result, refuses to overwrite an
  existing configuration and adds generated files to `.gitignore` (`--no-ignore` to skip).
  Non-interactive with `--yes`; `--dry-run` writes nothing.
- **Public CLI launcher.** Installing the plugin also installs `herdr-crew` in
  `~/.local/bin` (or `CREW_BIN_DIR`). It resolves the registered plugin on every call, so
  reinstalling updates it. `--uninstall-launcher` removes only a launcher it owns.
- **`check` reports what it verified.** It resolves `git`, `herdr` (`HERDR_BIN_PATH` when
  set) and the configured agents to executable files, prints their versions, requires
  herdr 0.9.1+, validates `worktrees.base` offline, says whether the base still needs a
  fetch, checks existing role worktrees, and names what it does not check (network
  access, agent sign-in).
- A stateful herdr simulator runs full bring-up, recovery and Codex flows in the regular
  test suite, and a weekly `real-herdr.yml` workflow tests against a pinned herdr 0.9.3.

### Changed

- **Project isolation is enforced before any change.** `up`, `startup`, `add` and `close`
  verify that a workspace with the project's label really belongs to this repository
  (main checkout or registered worktree) and stop on label collisions.
- **Generated files stay inside the project.** `board.file` and `worktrees.dir` may no
  longer be absolute or leave the project with `..`; symlinked destinations are
  rejected. Generated files are written through exclusive temporary files and replaced
  atomically. Configurations that pointed outside the project must be moved inside it.
- **Reused worktrees must be real.** A directory under `worktrees.dir` is reused only if
  it is a Git worktree registered to this repository; empty folders, files, links and
  stale or borrowed registrations are rejected instead of being used as agent
  directories.
- `up` validates `worktrees.base` (configured remote, valid branch name) before its
  first change, instead of failing after creating the workspace.
- The board viewer applies the generated schema's rules: `$schema`, `note` and a
  session's `updatedAt` must be strings when present (no `null`), and `version` accepts
  `1.0`. An equivalence test keeps the viewer and the schema aligned.
- The startup fallback is easier to discover: `check` explains that `herdr` only attaches
  to a running server and prints the exact `up --no-attach` command.

### Fixed

- `board --interval` no longer panics on `inf`, `NaN` or huge values; values that are not
  finite, round to zero or exceed 3600 seconds are usage errors (exit 2).
- Crew setup validates its roots and launcher destinations.

## [0.1.0] - 2026-09-26

First tagged version: a herdr plugin that starts one Claude Code session per role in a
herdr workspace from a versioned `.herdr/crew.toml`, with optional Git worktrees and
extra instances, a startup hook that brings a project up from plain `herdr` and repairs
it on restore, and a terminal status board fed by `.herdr/status.json`.

[Unreleased]: https://github.com/rarce/herdr-crew/compare/v0.17.0...HEAD
[0.17.0]: https://github.com/rarce/herdr-crew/compare/v0.16.1...v0.17.0
[0.16.1]: https://github.com/rarce/herdr-crew/compare/v0.16.0...v0.16.1
[0.16.0]: https://github.com/rarce/herdr-crew/compare/v0.15.0...v0.16.0
[0.15.0]: https://github.com/rarce/herdr-crew/compare/v0.14.2...v0.15.0
[0.14.2]: https://github.com/rarce/herdr-crew/compare/v0.14.1...v0.14.2
[0.14.1]: https://github.com/rarce/herdr-crew/compare/v0.14.0...v0.14.1
[0.14.0]: https://github.com/rarce/herdr-crew/compare/v0.13.0...v0.14.0
[0.13.0]: https://github.com/rarce/herdr-crew/compare/v0.12.1...v0.13.0
[0.12.1]: https://github.com/rarce/herdr-crew/compare/v0.12.0...v0.12.1
[0.12.0]: https://github.com/rarce/herdr-crew/compare/v0.11.0...v0.12.0
[0.11.0]: https://github.com/rarce/herdr-crew/compare/v0.10.0...v0.11.0
[0.10.0]: https://github.com/rarce/herdr-crew/compare/v0.9.0...v0.10.0
[0.9.0]: https://github.com/rarce/herdr-crew/compare/v0.8.0...v0.9.0
[0.8.0]: https://github.com/rarce/herdr-crew/compare/v0.7.1...v0.8.0
[0.7.1]: https://github.com/rarce/herdr-crew/compare/v0.7.0...v0.7.1
[0.7.0]: https://github.com/rarce/herdr-crew/compare/v0.6.0...v0.7.0
[0.6.0]: https://github.com/rarce/herdr-crew/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/rarce/herdr-crew/compare/v0.4.2...v0.5.0
[0.4.2]: https://github.com/rarce/herdr-crew/compare/v0.4.1...v0.4.2
[0.4.1]: https://github.com/rarce/herdr-crew/compare/v0.4.0...v0.4.1
[0.4.0]: https://github.com/rarce/herdr-crew/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/rarce/herdr-crew/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/rarce/herdr-crew/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/rarce/herdr-crew/releases/tag/v0.1.0
