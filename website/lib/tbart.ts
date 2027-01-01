// templebash text art on a 2D canvas, ported from the design's TBArt player.
import type { Palette } from './themes.ts';

export type Frame = { lines: string[]; roles: string[] };
type Delta = { changed: [row: number, line: string, roles: string][] };

export type Piece = Frame & {
  name: string;
  columns: number;
  rows: number;
  frame_ms?: number;
  frames?: (Frame | Delta)[];
};

export type Player = {
  setPiece(piece: Piece): void;
  setPalette(palette: Palette): void;
  destroy(): void;
};

export function isPiece(value: unknown): value is Piece {
  return (
    typeof value === 'object' &&
    value !== null &&
    'name' in value &&
    typeof value.name === 'string' &&
    'columns' in value &&
    typeof value.columns === 'number' &&
    'rows' in value &&
    typeof value.rows === 'number' &&
    'lines' in value &&
    Array.isArray(value.lines) &&
    'roles' in value &&
    Array.isArray(value.roles)
  );
}

// The role letters a piece paints its cells with.
const ROLES = {
  t: 'fg',
  d: 'dim',
  f: 'faint',
  a: 'acc',
  r: 'red',
  g: 'green',
  y: 'yellow',
  b: 'blue',
  m: 'magenta',
  c: 'cyan',
} as const satisfies Record<string, keyof Palette>;

// Arms of U+2500..U+257F as up,down,left,right (1 light, 2 heavy, 3 double). Same table as the app's renderer.
const ARMS = (
  '0011 0022 1100 2200 0000 0000 0000 0000 0000 0000 0000 0000 0101 0102 0201 0202 ' +
  '0110 0120 0210 0220 1001 1002 2001 2002 1010 1020 2010 2020 1101 1102 2101 1201 ' +
  '2201 2102 1202 2202 1110 1120 2110 1210 2210 2120 1220 2220 0111 0121 0112 0122 ' +
  '0211 0221 0212 0222 1011 1021 1012 1022 2011 2021 2012 2022 1111 1121 1112 1122 ' +
  '2111 1211 2211 2121 2112 1221 1212 2122 1222 2221 2212 2222 0000 0000 0000 0000 ' +
  '0033 3300 0103 0301 0303 0130 0310 0330 1003 3001 3003 1030 3010 3030 1103 3301 ' +
  '3303 1130 3310 3330 0133 0311 0333 1033 3011 3033 1133 3311 3333 0000 0000 0000 ' +
  '0000 0000 0000 0000 0010 1000 0001 0100 0020 2000 0002 0200 0012 1200 0021 2100'
).split(' ');

function unpack(piece: Piece): [Frame, ...Frame[]] {
  let previous: Frame = { lines: piece.lines, roles: piece.roles };
  const frames: [Frame, ...Frame[]] = [previous];
  for (const next of piece.frames ?? []) {
    if ('changed' in next) {
      const lines = previous.lines.slice();
      const roles = previous.roles.slice();
      for (const [row, line, role] of next.changed) {
        lines[row] = line;
        roles[row] = role;
      }
      previous = { lines, roles };
    } else {
      previous = next;
    }
    frames.push(previous);
  }
  return frames;
}

type Box = { x: number; y: number; w: number; h: number };
type Rect = [x0: number, y0: number, x1: number, y1: number];

// One box drawing, block or braille character in its pixel box: fonts leave gaps between these.
function shape(g: CanvasRenderingContext2D, code: number, { x, y, w, h }: Box) {
  const t = Math.max(1, Math.round(h / 18));
  const bx = (w - t) >> 1;
  const by = (h - t) >> 1;
  const fill = (x0: number, y0: number, x1: number, y1: number) => {
    if (x1 > x0 && y1 > y0) g.fillRect(x + x0, y + y0, x1 - x0, y1 - y0);
  };

  if (code >= 0x2800) {
    const bits = code - 0x2800;
    const radius = Math.max(0.7, Math.min(w / 4, h / 8) * 0.7);
    g.beginPath();
    for (let i = 0; i < 8; i++) {
      if (!((bits >> i) & 1)) continue;
      const cx = x + (w * (i < 3 || i === 6 ? 1 : 3)) / 4;
      const cy = y + (h * ((i < 6 ? i % 3 : 3) * 2 + 1)) / 8;
      g.moveTo(cx + radius, cy);
      g.arc(cx, cy, radius, 0, 7);
    }
    g.fill();
  } else if (code >= 0x2580) {
    const eighths = (size: number, n: number) => Math.floor((size * n + 4) / 8);
    const mx = w >> 1;
    const my = h >> 1;
    if (code === 0x2580) fill(0, 0, w, my);
    else if (code <= 0x2588) fill(0, h - eighths(h, code - 0x2580), w, h);
    else if (code <= 0x258f) fill(0, 0, eighths(w, 0x2590 - code), h);
    else if (code === 0x2590) fill(mx, 0, w, h);
    else if (code <= 0x2593) {
      const alpha = g.globalAlpha;
      g.globalAlpha = (alpha * ([64, 128, 191][code - 0x2591] ?? 255)) / 255;
      fill(0, 0, w, h);
      g.globalAlpha = alpha;
    } else if (code === 0x2594) fill(0, 0, w, eighths(h, 1));
    else if (code === 0x2595) fill(w - eighths(w, 1), 0, w, h);
    else {
      const quadrants = [4, 8, 1, 13, 9, 7, 11, 2, 6, 14][code - 0x2596] ?? 0;
      if (quadrants & 1) fill(0, 0, mx, my);
      if (quadrants & 2) fill(mx, 0, w, my);
      if (quadrants & 4) fill(0, my, mx, h);
      if (quadrants & 8) fill(mx, my, w, h);
    }
  } else if ((code >= 0x2504 && code <= 0x250b) || (code >= 0x254c && code <= 0x254f)) {
    const double = code >= 0x254c;
    const k = double ? code - 0x254c : code - 0x2504;
    const dashes = double ? 2 : k < 4 ? 3 : 4;
    const vertical = double ? k >= 2 : k % 4 >= 2;
    const heavy = k % 2;
    const length = vertical ? h : w;
    const thickness = heavy ? 2 * t : t;
    const at = (((vertical ? w : h) - t) >> 1) - (heavy ? t >> 1 : 0);
    for (let d = 0; d < dashes; d++) {
      let from = Math.floor((d * length) / dashes);
      let to = Math.floor(((d + 1) * length) / dashes);
      const gap = Math.max(1, Math.floor((to - from) / 3));
      from += gap >> 1;
      to -= gap - (gap >> 1);
      if (vertical) fill(at, from, at + thickness, to);
      else fill(from, at, to, at + thickness);
    }
  } else if (code >= 0x256d && code <= 0x2573) {
    g.strokeStyle = g.fillStyle;
    g.lineWidth = t;
    g.beginPath();
    if (code <= 0x2570) {
      const dx = code === 0x256d || code === 0x2570 ? 1 : -1;
      const dy = code <= 0x256e ? 1 : -1;
      const px = bx + t / 2;
      const py = by + t / 2;
      const radius = Math.min(px, py, w - px, h - py);
      g.moveTo(x + px, y + (dy > 0 ? h : 0));
      g.arcTo(x + px, y + py, x + px + dx * radius, y + py, radius);
      g.lineTo(x + (dx > 0 ? w : 0), y + py);
    } else {
      if (code !== 0x2572) {
        g.moveTo(x, y + h);
        g.lineTo(x + w, y);
      }
      if (code !== 0x2571) {
        g.moveTo(x, y);
        g.lineTo(x + w, y + h);
      }
    }
    g.stroke();
  } else {
    lines(g, code, { x, y, w, h }, { t, bx, by, fill });
  }
}

type Pen = { t: number; bx: number; by: number; fill: (...rect: Rect) => void };

// Light, heavy and double box lines: four arms from the middle of the cell.
function lines(g: CanvasRenderingContext2D, code: number, { w, h }: Box, { t, bx, by, fill }: Pen) {
  const [up = 0, down = 0, left = 0, right = 0] = [...(ARMS[code - 0x2500] ?? '0000')].map(Number);
  const span = (base: number, weight: number): [number, number] =>
    weight === 2
      ? [base - (t >> 1), base - (t >> 1) + 2 * t]
      : weight === 3
        ? [base - t, base + 2 * t]
        : [base, base + t];
  // Where an arm stops: past the lines crossing it, or at the near rail of a double line running through.
  const reach = (base: number, a: number, b: number, own: number, opposite: number, fromStart: boolean) => {
    if (a === 3 && b === 3 && !opposite && own !== 3) return fromStart ? base : base + t;
    const ends = [a, b].filter(Boolean).map((weight) => span(base, weight)[fromStart ? 1 : 0]);
    if (!ends.length) return fromStart ? base + t : base;
    return fromStart ? Math.max(...ends) : Math.min(...ends);
  };
  const u = span(bx, up);
  const d = span(bx, down);
  const l = span(by, left);
  const r = span(by, right);
  const arms: [weight: number, ...rect: Rect][] = [
    [up, u[0], 0, u[1], reach(by, left, right, up, down, true)],
    [down, d[0], reach(by, left, right, down, up, false), d[1], h],
    [left, 0, l[0], reach(bx, up, down, left, right, true), l[1]],
    [right, reach(bx, up, down, right, left, false), r[0], w, r[1]],
  ];
  let rails: Rect[] = arms.filter(([weight]) => weight === 3).map(([, ...rect]) => rect);
  const cuts: [number, Rect][] = [
    [up, [bx, 0, bx + t, by + t]],
    [down, [bx, by, bx + t, h]],
    [left, [0, by, bx + t, by + t]],
    [right, [bx, by, w, by + t]],
  ];
  // Cut the gap of a double line out of the rails without clearing the background.
  for (const [weight, cut] of cuts) {
    if (weight !== 3) continue;
    rails = rails.flatMap((rail): Rect[] => {
      const x0 = Math.max(rail[0], cut[0]);
      const y0 = Math.max(rail[1], cut[1]);
      const x1 = Math.min(rail[2], cut[2]);
      const y1 = Math.min(rail[3], cut[3]);
      if (x0 >= x1 || y0 >= y1) return [rail];
      return [
        [rail[0], rail[1], rail[2], y0],
        [rail[0], y1, rail[2], rail[3]],
        [rail[0], y0, x0, y1],
        [x1, y0, rail[2], y1],
      ];
    });
  }
  for (const rail of rails) fill(...rail);
  for (const [weight, ...rect] of arms) if (weight && weight !== 3) fill(...rect);
}

type Rgba = [number, number, number, number];
type Role = keyof typeof ROLES;
type Colors = Record<Role, Rgba>;

function isRole(value: string): value is Role {
  return value in ROLES;
}

const ROLE_KEYS = Object.keys(ROLES).filter(isRole);
const FADE_MS = 350;

function rgba(color: string): Rgba {
  const value = Number.parseInt(color.slice(1), 16);
  return [(value >> 16) & 255, (value >> 8) & 255, value & 255, 255];
}

function colorsOf(palette: Palette): Colors {
  const at = (role: Role) => rgba(palette[ROLES[role]]);
  return {
    t: at('t'),
    d: at('d'),
    f: at('f'),
    a: at('a'),
    r: at('r'),
    g: at('g'),
    y: at('y'),
    b: at('b'),
    m: at('m'),
    c: at('c'),
  };
}

// Draws `piece` as large as fits in the canvas, whose size CSS must set. It stops off screen,
// in a hidden tab and under reduced motion.
export function play(
  canvas: HTMLCanvasElement,
  first: Piece,
  { palette, cellRatio }: { palette: Palette; cellRatio: number },
): Player | null {
  const context = canvas.getContext('2d');
  if (!context) return null;
  const ctx = context;
  const still = window.matchMedia('(prefers-reduced-motion: reduce)');
  const family = getComputedStyle(canvas).fontFamily;

  let piece = first;
  let frames = unpack(piece);
  let index = 0;
  let elapsed = 0;
  let cell = 1;
  let offsetX = 0;
  let offsetY = 0;
  let colors = colorsOf(palette);
  let target = colors;
  let fade: { from: Colors; start: number } | null = null;
  let seen = true;
  let ready = false;
  let dirty = true;
  let destroyed = false;
  let raf = 0;
  let last = 0;

  function draw() {
    if (!ready) return;
    dirty = false;
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    const height = cell * cellRatio;
    const size = cell / 0.6;
    const baseline = (height - 1.32 * size) / 2 + 1.02 * size;
    ctx.save();
    ctx.font = `${size}px ${family}`;
    ctx.textAlign = 'center';
    ctx.textBaseline = 'alphabetic';
    const fills = Object.fromEntries(
      ROLE_KEYS.map((role) => {
        const [r, g, b, a] = colors[role];
        return [role, `rgba(${r},${g},${b},${a / 255})`];
      }),
    );
    const frame = frames[index] ?? frames[0];
    for (let row = 0; row < piece.rows; row++) {
      const line = frame.lines[row] ?? '';
      const roles = frame.roles[row] ?? '';
      const y0 = Math.round(offsetY + row * height);
      const y1 = Math.round(offsetY + (row + 1) * height);
      for (let column = 0; column < piece.columns; column++) {
        const char = line[column];
        if (char === undefined || char === ' ') continue;
        const x0 = Math.round(offsetX + column * cell);
        const x1 = Math.round(offsetX + (column + 1) * cell);
        const code = char.charCodeAt(0);
        ctx.fillStyle = fills[roles[column] ?? 't'] ?? fills.t ?? '';
        if ((code >= 0x2500 && code <= 0x259f) || (code >= 0x2800 && code <= 0x28ff)) {
          shape(ctx, code, { x: x0, y: y0, w: x1 - x0, h: y1 - y0 });
        } else {
          ctx.fillText(char, (x0 + x1) / 2, y0 + baseline);
        }
      }
    }
    ctx.restore();
  }

  function resize() {
    const ratio = window.devicePixelRatio || 1;
    if (!canvas.clientWidth) return;
    const width = Math.round(canvas.clientWidth * ratio);
    const height = Math.round(canvas.clientHeight * ratio);
    if (canvas.width !== width || canvas.height !== height) {
      canvas.width = width;
      canvas.height = height;
    }
    cell = Math.min(width / piece.columns, height / (piece.rows * cellRatio));
    offsetX = Math.round((width - piece.columns * cell) / 2);
    offsetY = Math.round((height - piece.rows * cell * cellRatio) / 2);
    draw();
  }

  function tick(now: number) {
    const passed = last ? Math.min(now - last, 250) : 0;
    raf = 0;
    last = now;
    if (fade) {
      const k = still.matches ? 1 : Math.min(1, Math.max(0, (now - fade.start) / FADE_MS));
      const eased = 1 - (1 - k) ** 3;
      const { from } = fade;
      colors = { ...target };
      for (const role of ROLE_KEYS) {
        const [a, b] = [from[role], target[role]];
        const mix = (channel: 0 | 1 | 2 | 3) => Math.round(a[channel] + (b[channel] - a[channel]) * eased);
        colors[role] = [mix(0), mix(1), mix(2), mix(3)];
      }
      if (k === 1) fade = null;
      dirty = true;
    }
    const moving = seen && !still.matches && !document.hidden && frames.length > 1;
    if (moving) {
      const duration = piece.frame_ms ?? 150;
      elapsed += passed;
      if (elapsed >= duration) {
        index = (index + Math.floor(elapsed / duration)) % frames.length;
        elapsed %= duration;
        dirty = true;
      }
    }
    if (still.matches && index) {
      index = 0;
      dirty = true;
    }
    if (dirty) draw();
    if (moving || fade) kick();
    else last = 0;
  }

  function kick() {
    if (!raf && !destroyed) raf = requestAnimationFrame(tick);
  }

  const restart = () => {
    last = 0;
    dirty = true;
    kick();
  };
  // Also on window: zoom changes the pixel ratio without changing the box.
  const sizes = new ResizeObserver(resize);
  sizes.observe(canvas);
  window.addEventListener('resize', resize);
  const visibility = new IntersectionObserver((entries) => {
    seen = entries.at(-1)?.isIntersecting ?? true;
    if (seen) kick();
  });
  visibility.observe(canvas);
  document.addEventListener('visibilitychange', restart);
  document.fonts.addEventListener('loadingdone', restart);
  still.addEventListener('change', restart);

  const start = () => {
    if (destroyed) return;
    ready = true;
    resize();
    restart();
  };
  void document.fonts.load(`16px ${family}`).then(start, start);

  return {
    setPiece(next) {
      piece = next;
      frames = unpack(next);
      index = 0;
      elapsed = 0;
      resize();
      restart();
    },
    setPalette(next) {
      fade = { from: colors, start: performance.now() };
      target = colorsOf(next);
      kick();
    },
    destroy() {
      destroyed = true;
      cancelAnimationFrame(raf);
      sizes.disconnect();
      visibility.disconnect();
      window.removeEventListener('resize', resize);
      document.removeEventListener('visibilitychange', restart);
      document.fonts.removeEventListener('loadingdone', restart);
      still.removeEventListener('change', restart);
    },
  };
}
