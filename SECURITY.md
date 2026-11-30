# Security policy

## Reporting a vulnerability

Please do not open a public issue for security problems. Report them privately through
GitHub: [report a vulnerability](https://github.com/rarce/herdr-crew/security/advisories/new)
(also under the repository's **Security** tab).

Include what an attacker controls, what they gain, the herdr-crew and herdr versions, and
the steps or a proof of concept. Leave out real credentials and private data.

herdr-crew is maintained by one person on a best-effort basis. The aim is to acknowledge
a report within a week, agree on a fix and disclosure date with you, and credit you in the
advisory unless you prefer otherwise.

## Supported versions

Only the latest release receives security fixes. herdr-crew is experimental (0.x), so a
fix ships as a new release rather than a backport.

| Version        | Supported |
| -------------- | --------- |
| Latest release | Yes       |
| Older releases | No        |

## Dependencies

`Cargo.lock` is checked against the [RustSec advisory database](https://rustsec.org/) with
`cargo audit` when dependencies change and weekly, and Dependabot proposes updates for
crates and GitHub Actions every week. A vulnerable dependency that affects herdr-crew is
fixed in a new release.

## What herdr-crew can do on your machine

These are the boundaries a report would most likely cross:

- **Files.** Inside the project, it writes only `.herdr/` (board, schema, prompts, Codex
  snapshots and bindings), `.gitignore` during `init`, Git worktrees under
  `worktrees.dir`, and in the repository's common Git directory, the project lock
  `herdr-crew.lock` and (in wiki memory mode) `herdr-crew-memory-dir`. Outside the project,
  it writes the public launcher (`~/.local/bin` or `CREW_BIN_DIR`), out-of-repo
  operational memory under `$XDG_DATA_HOME/herdr-crew/memory/` (default
  `~/.local/share/herdr-crew/memory/`, or `CREW_MEMORY_DIR` before pinning) when
  `[memory] mode = "wiki"` is enabled, private per-user one-shot `agy` launch bindings
  under `~/.herdr-crew-agy/` (`0700`), and—only through explicit install commands—one
  `SessionStart` entry in `$CODEX_HOME/hooks.json` (`codex-install`),
  `$PI_CODING_AGENT_DIR/extensions/herdr-crew.ts` (`pi-install`), the `"herdr-crew"`
  entry in `~/.gemini/config/hooks.json` (`agy-install`), and
  `$HERDR_APP_HOME/mods/herdr-crew/` (`app-install`). Paths that leave the project,
  absolute paths and symlinked destinations are rejected, and wiki memory refuses
  directories belonging to another checkout or not created by `herdr-crew`.
- **Processes.** It runs `git`, `herdr` (or `hc` / `herdr-app` on herdr-core), and the
  configured agent CLIs (`claude`, `codex`, `pi`, `agy`), starting agents with the role
  prompts from `crew.toml`.
- **Sessions.** It acts only on the herdr workspace (or herdr-core space and terminals)
  whose label and panes belong to the project, and stops on collisions.

Examples of vulnerabilities: a write, deletion or worktree outside those locations; wiki
memory escaping its pinned directory; a command or argument injected from `crew.toml`,
the board, operational memory or a branch name; acting on another project's workspace; or
the installed hooks, extension or app mod (`codex-install`, `pi-install`, `agy-install`,
`app-install`) leaking or replacing configuration they do not own.

## Treat `crew.toml` like code

A `crew.toml` decides which agents run (`claude`, `codex`, `pi`, `agy`), with which
prompts, which operational memory mode is used, and each agent's sandbox, approval and
directory options (for example Codex `sandbox = "danger-full-access"` with
`approval_policy = "never"`, or `agy` `mode` and `additional_dirs`). Read a project's
`.herdr/crew.toml` before running `herdr-crew up` in a repository you did not write, just
as you would read its build scripts. That herdr-crew honors such a configuration is
documented behavior, not a vulnerability.

## Out of scope

- Vulnerabilities in `herdr`, `herdr-core`/`herdr-app`, Claude Code, Codex, `pi`,
  Antigravity CLI (`agy`), or Git themselves: report them to those projects.
- What an agent does with the prompts and permissions its configuration gives it,
  including prompt injection through repository content.
- Attacks that require control of your user account, shell startup files or `PATH`.
- Plugins in the herdr marketplace are not reviewed by herdr; read the source before
  installing any plugin, this one included.
