// What the prompt understands.
import type { SectionId } from './sections.ts';
import { SYSTEM_NAMES, SYSTEMS, isSystem, type System } from './system.ts';
import { PALETTES, THEMES, isTheme, type Theme } from './themes.ts';

export type Command =
  | { kind: 'empty' }
  | { kind: 'menu' }
  | { kind: 'theme-list' }
  | { kind: 'theme'; theme: Theme }
  | { kind: 'unknown-theme'; name: string }
  | { kind: 'art' }
  | { kind: 'download'; system: System | null }
  | { kind: 'unknown-system'; name: string }
  | { kind: 'section'; section: Exclude<SectionId, 'install'> }
  | { kind: 'install'; system: System | null }
  | { kind: 'open'; target: 'guide' | 'source' }
  | { kind: 'help' }
  | { kind: 'clear' }
  | { kind: 'app-only'; command: string }
  | { kind: 'unknown'; shown: string };

export function parseCommand(raw: string): Command {
  const typed = raw.trim().toLowerCase().replace(/\s+/g, ' ');
  if (!typed) return { kind: 'empty' };
  if (typed === '/') return { kind: 'menu' };

  const [word = '', ...rest] = typed.split(' ');
  const argument = rest.join(' ');

  // help, theme and clear also work without the slash.
  switch (word.startsWith('/') ? word : `bare ${word}`) {
    case '/theme':
    case 'bare theme':
      if (!argument) return { kind: 'theme-list' };
      return isTheme(argument) ? { kind: 'theme', theme: argument } : { kind: 'unknown-theme', name: argument };
    case '/download':
      if (!argument) return { kind: 'download', system: null };
      return isSystem(argument) ? { kind: 'download', system: argument } : { kind: 'unknown-system', name: argument };
    case '/install':
      if (!argument) return { kind: 'install', system: null };
      return isSystem(argument) ? { kind: 'install', system: argument } : { kind: 'unknown-system', name: argument };
    case '/gallery':
      if (!argument) return { kind: 'section', section: 'gallery' };
      break;
    case '/templates':
      if (!argument) return { kind: 'section', section: 'templates' };
      break;
    case '/agents':
      if (!argument) return { kind: 'section', section: 'agents' };
      break;
    case '/help':
    case 'bare help':
      if (!argument) return { kind: 'help' };
      break;
    case '/clear':
    case 'bare clear':
      if (!argument) return { kind: 'clear' };
      break;
    case '/art':
      if (!argument) return { kind: 'art' };
      break;
    case '/guide':
      if (!argument) return { kind: 'open', target: 'guide' };
      break;
    case '/source':
      if (!argument) return { kind: 'open', target: 'source' };
      break;
    case '/plugins':
    case '/mcp':
    case '/skills':
      return { kind: 'app-only', command: word };
  }
  return { kind: 'unknown', shown: raw.trim().slice(0, 14) };
}

export type MenuRow = { command: string; text: string; theme?: Theme };
export type Menu = { title: 'commands' | 'themes' | 'downloads' | 'install'; rows: MenuRow[] };

const COMMANDS: MenuRow[] = [
  { command: '/theme', text: 'Change the colors' },
  { command: '/art', text: 'Show the next scene' },
  { command: '/download', text: 'Get templebash' },
  { command: '/gallery', text: 'See themes and art' },
  { command: '/templates', text: 'See start screens' },
  { command: '/agents', text: 'See plugins and MCP' },
  { command: '/install', text: 'See how to install' },
  { command: '/guide', text: 'Read the guide' },
  { command: '/source', text: 'See the code' },
  { command: '/help', text: 'List what works here' },
];

function themeRows(current: Theme): MenuRow[] {
  return THEMES.map((theme) => ({
    command: `/theme ${theme}`,
    text: theme === current ? 'in use now' : PALETTES[theme].light ? 'light' : 'dark',
    theme,
  }));
}

const DOWNLOAD_ROWS: MenuRow[] = SYSTEMS.map((system) => ({
  command: `/download ${system}`,
  text: `Files for ${SYSTEM_NAMES[system]}`,
}));

const INSTALL_ROWS: MenuRow[] = SYSTEMS.map((system) => ({
  command: `/install ${system}`,
  text: `Steps for ${SYSTEM_NAMES[system]}`,
}));

// The rows the menu offers for the typed text.
export function menuFor(input: string, current: Theme): Menu {
  const typed = input.toLowerCase();
  const menu: Menu = typed.startsWith('/theme ')
    ? { title: 'themes', rows: themeRows(current) }
    : typed.startsWith('/download ')
      ? { title: 'downloads', rows: DOWNLOAD_ROWS }
      : typed.startsWith('/install ')
        ? { title: 'install', rows: INSTALL_ROWS }
        : { title: 'commands', rows: COMMANDS };
  return { ...menu, rows: typed.startsWith('/') ? menu.rows.filter((row) => row.command.startsWith(typed)) : [] };
}

const COMPLETIONS = [
  ...COMMANDS.map((row) => row.command),
  ...THEMES.map((theme) => `/theme ${theme}`),
  ...DOWNLOAD_ROWS.map((row) => row.command),
  ...INSTALL_ROWS.map((row) => row.command),
  'help',
  'clear',
];

// The gray text after the cursor. `picked` is the highlighted menu row, if the menu is open.
export function suggestionFor(input: string, picked: MenuRow | undefined): string {
  if (!input) return '';
  const typed = input.toLowerCase();
  if (picked?.command.startsWith(typed) && picked.command !== typed) return picked.command.slice(typed.length);
  const hit = COMPLETIONS.find((command) => command.length > typed.length && command.startsWith(typed));
  return hit ? hit.slice(typed.length) : '';
}
