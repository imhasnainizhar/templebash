Rev: 1 | Updated: 2026-12-29

# Plan: library mode for plugins, skills and MCP servers (U-55)

Status: **proposed, not built.** Nothing starts before the questions at the end are answered. Extends plug-01 to 08.

## What the user sees

`/plugin` (and `/plugins`, which exists today) turns the focused view into the library. The shell under it keeps running; Esc returns to it. It is drawn on the character grid like the start screen, with the active theme.

```
╔═ Library ═══════════════════════════════════════════════════╗
║  Plugins    [ Skills ]    MCP servers    Installed          ║
║ ┌─ Search ────────────────────────────────────────────────┐ ║
║ │ react test_                                             │ ║
║ └─────────────────────────────────────────────────────────┘ ║
║ > skill-name          owner/repo            installs        ║
║   skill-name          owner/repo            installs        ║
║ ─ Details ───────────────────────────────────────────────── ║
║   source link, safety result, what will be run              ║
║   Add to:  [x] Claude Code   [ ] Codex   [ ] Cursor         ║
║   For:     (o) me everywhere  ( ) this folder only          ║
║ Enter add   Tab next tab   Esc back to the shell            ║
╚═════════════════════════════════════════════════════════════╝
```

| Tab | Holds | Comes from |
|---|---|---|
| Plugins | Claude and Codex plugins, as in 0.4 | `claude plugin`, `codex plugin` |
| Skills | search and add | skills.sh |
| MCP servers | search and add | the official MCP registry |
| Installed | everything on this computer, by agent; remove | the agents' own commands |

`/plugins claude` and `/plugins codex` keep working and open the library filtered to that tool.

## Proposed rules (move to `rules/plugins.md` once the user agrees)

- `/plugin` opens the library in the focused view. Esc returns to the shell exactly as it was.
- Results change while the user types; the window never waits for the network.
- Only agents installed on this computer are offered. An agent that is found is ticked only if it was ticked last time.
- Before adding, the user sees the source, the agents, the scope and the command that will run.
- A skill with a failed or missing safety result is marked as such. One rated critical cannot be added from the library.
- The MCP registry shows no safety rating, so each server says "not checked for safety".
- Nothing is added, updated or removed without the user pressing the key for it. The agent's own error text is shown.
- Without a connection, Installed still works and the other tabs say that they need the internet.
- A key or password that a server needs is never shown on screen, logged or stored by templebash.

## Offline (U-08, BR-scope-01)

Browsing needs the internet; today templebash never uses it. Proposal: the first time, the library asks "Browsing connects to skills.sh and registry.modelcontextprotocol.io. Your search words are sent there. Allow?" It connects only while the library is open. Everything else stays offline, and Settings can turn this off. BR-scope-01 changes only if the user says yes.

## How it works

| Part | Way | Checked on 2026-12-29 |
|---|---|---|
| Skill search | `GET skills.sh/api/search?q=…` returns name, source, installs | read in the `skills` 1.13.1 program (MIT). skills.sh itself could not be opened from the build machine |
| Add a skill | run a pinned `skills add <source> --skill <name> -a <agent> [-g] --audit`, with `DO_NOT_TRACK=1` | read: `--audit` keeps the safety check on while usage reporting is off |
| MCP search | `GET registry.modelcontextprotocol.io/v0.1/servers?search=…&version=latest`, no sign-in, at least 3 characters | called, works. The registry calls itself a preview |
| Add to Claude Code | `claude mcp add --scope user\|project …` | documented; no machine-readable list found |
| Add to Codex | `codex mcp add <name> --url <url>` or `-- <command>`; `codex mcp list --json` | read in Codex's source |

- `-y` is never passed to `skills add`: with it the program installs even a skill rated critical.
- Adding skills needs Node.js 22.20 or later. Without it, search works and Add explains what is missing.
- Rejected: `npx skills find` for search. It starts Node for each search, prints text meant for people, and reports the query as usage data.
- Rejected: installing skills with our own code. The `skills` program already knows the folders of more than 70 agents, and they change.
- Downloaded names and descriptions are untrusted: control characters are removed before drawing, and values go to programs as separate arguments, never through a shell.

New crate `tb-library`: search, results and add requests, behind one trait per source. It knows nothing about drawing. `tb-plugins` stays the only place that runs Claude and Codex. `tb-app` draws the view.

## Slices, one small pull request each

| # | Slice | Needs |
|---|---|---|
| L1 | Proof: real search answers, `skills add` without a terminal, adding a server to Claude and Codex, on three systems | answers below |
| L2 | Library view: tabs, search box, list, keys; Plugins and Installed tabs, no network | L1 |
| L3 | Permission question, network switch, skill search | L2 |
| L4 | Add and remove skills: agents, scope, safety result | L3 |
| L5 | MCP search, add and remove, for Claude and Codex | L3 |
| L6 | README, pictures, help text | L4, L5 |

## Risks

| Risk | Plan |
|---|---|
| Harmful skills. Snyk reports a December 2026 campaign on skills.sh, some of it rated Safe | show source and rating, never add unasked, block critical; a rating is no proof |
| Terms of skills.sh for use inside another app are unread | read them before L3; without permission, open skills.sh in the browser |
| The search address is the `skills` program's own and may change | one small module; on an unknown answer the tab says so |
| Search words reach skills.sh | said in the permission question |

## Questions for the user

1. May the library use the internet while it is open? Default: yes, after the question above.
2. Which agents first? Skills: every agent found on the computer. MCP: Claude Code and Codex first. Default: yes to both.
3. Version: 0.5.0 before 1.0, or 1.0 first? U-37 said 0.4, then 1.0. Default: 0.5.0 first.
