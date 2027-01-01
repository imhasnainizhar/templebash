import palettes from '../public/art/palettes.json' with { type: 'json' };

export type Theme = keyof typeof palettes;
export type Palette = (typeof palettes)[Theme];

export const PALETTES: Record<Theme, Palette> = palettes;

export const THEMES = [
  'midnight',
  'daylight',
  'organic',
  'mars',
  'forest',
  'ocean',
  'dusk',
  'blossom',
] as const satisfies readonly Theme[];

export const DEFAULT_THEME: Theme = 'midnight';

export function isTheme(value: string): value is Theme {
  return (THEMES as readonly string[]).includes(value);
}

export function themeName(theme: Theme): string {
  return theme.charAt(0).toUpperCase() + theme.slice(1);
}

function rule(selector: string, p: Palette): string {
  const vars = {
    bg: p.bg,
    bg2: p.bg2,
    fg: p.fg,
    dim: p.dim,
    faint: p.faint,
    acc: p.acc,
    accfg: p.accfg,
    cur: p.cur,
    user: p.green,
    path: p.blue,
  };
  const body = Object.entries(vars)
    .map(([name, value]) => `--${name}:${value}`)
    .join(';');
  return `${selector}{color-scheme:${p.light ? 'light' : 'dark'};${body}}`;
}

export function themeCss(): string {
  return THEMES.map((theme) => rule(`:root[data-theme="${theme}"]`, PALETTES[theme])).join('');
}
