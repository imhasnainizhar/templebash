// The agents section: drawings of the app's /plugins, /mcp and /skills screens, and what works for
// each agent. The wording of the screens follows crates/tb-app/src/library, the table docs/guide.md.
// Every entry in a drawing is an example.

export type ScreenLine =
  | { kind: 'head' | 'dim'; text: string }
  | { kind: 'row'; label: string; about?: string; note?: string; chosen?: boolean };

export type AgentScreen = {
  id: 'plugins' | 'mcp' | 'skills';
  title: string;
  tabs: readonly string[];
  shown: string;
  lines: readonly ScreenLine[];
  back: 'close' | 'back';
  does: string;
};

export const AGENT_SCREENS: readonly AgentScreen[] = [
  {
    id: 'plugins',
    title: 'Plugins',
    tabs: ['Installed', 'Discover', 'Marketplaces'],
    shown: 'Installed',
    back: 'close',
    does: 'See what is installed, search every marketplace, add, remove, update and turn plugins on and off, and manage marketplaces.',
    lines: [
      { kind: 'head', text: 'Claude' },
      { kind: 'row', label: 'example-review', about: '1.2.0', note: 'on', chosen: true },
      { kind: 'row', label: 'example-docs', about: '0.4.1', note: 'off' },
      { kind: 'row', label: 'example-commit', about: '2.0.0', note: 'on' },
      { kind: 'row', label: 'Claude account: sign in…' },
      { kind: 'head', text: 'Codex' },
      { kind: 'row', label: 'example-tests', about: '0.9.3', note: 'on' },
      { kind: 'row', label: 'example-lint', about: '1.1.0', note: 'off' },
    ],
  },
  {
    id: 'mcp',
    title: 'Claude MCP',
    tabs: ['Servers', 'Add'],
    shown: 'Servers',
    back: 'back',
    does: 'Pick an agent to see its saved servers without starting them. Add a server by filling in a form or pasting JSON, and tick the agents that get it. Values of keys are never shown.',
    lines: [
      { kind: 'row', label: '+ Add a server', chosen: true },
      { kind: 'row', label: '+ Add from pasted JSON' },
      { kind: 'row', label: 'Check the servers…' },
      { kind: 'row', label: 'Find servers (opens the browser)' },
      { kind: 'row', label: 'example-files', about: '/usr/local/bin/example-files', note: 'user' },
      { kind: 'row', label: 'example-search', about: 'https://example.com/mcp · keys: Authorization', note: 'user' },
      { kind: 'row', label: 'example-notes', about: 'example-notes --stdio · keys: NOTES_TOKEN', note: 'project' },
    ],
  },
  {
    id: 'skills',
    title: 'Skills',
    tabs: ['Installed', 'Add'],
    shown: 'Installed',
    back: 'close',
    does: 'See what is installed, and install a skill from a folder or a git address. You see its source and every file first.',
    lines: [
      { kind: 'row', label: '+ Add a skill', chosen: true },
      { kind: 'head', text: '/home/you/.agents/skills' },
      { kind: 'dim', text: 'Known to read it: Grok, Gemini CLI.' },
      { kind: 'row', label: 'example-release-notes', about: 'Drafts notes from commits' },
      { kind: 'head', text: '/home/you/.claude/skills' },
      { kind: 'dim', text: 'Known to read it: Claude.' },
      { kind: 'row', label: 'example-checklist', about: 'A checklist for a diff' },
      { kind: 'dim', text: 'Codex: skills are managed in Codex.' },
    ],
  },
];

export type Support = { agent: string; plugins: string; mcp: string; skills: string };

// Grouped by what was tried with the real program (docs/known-limits.md).
export const SUPPORT: readonly { tried: string | null; agents: readonly Support[] }[] = [
  {
    tried: null,
    agents: [
      { agent: 'Claude Code', plugins: 'yes', mcp: 'yes', skills: 'yes' },
      { agent: 'Codex', plugins: 'yes, updates in Codex', mcp: 'yes', skills: 'in Codex' },
    ],
  },
  {
    tried: 'Only listing, adding and removing MCP servers was tried with the real program:',
    agents: [
      { agent: 'Grok', plugins: 'in Grok', mcp: 'yes', skills: 'yes' },
      { agent: 'Cursor', plugins: 'in Cursor', mcp: 'yes', skills: 'in Cursor' },
    ],
  },
  {
    tried: 'Never tried with the real program. These follow the agents’ documents:',
    agents: [
      { agent: 'Gemini CLI', plugins: 'by address or folder', mcp: 'yes', skills: 'yes' },
      { agent: 'Antigravity', plugins: 'by address or folder, updates in Antigravity', mcp: 'yes', skills: 'yes' },
      { agent: 'Copilot CLI', plugins: 'by address or folder', mcp: 'yes', skills: 'yes' },
      { agent: 'Devin', plugins: 'in Devin', mcp: 'yes', skills: 'yes' },
    ],
  },
];
