// The latest release as rows of the download table.
import { RELEASES_URL, SOURCE_URL } from './links.ts';
import { SYSTEMS, type System } from './system.ts';

export type Row = { system: System; file: string; url: string; size: number | null };

export type Downloads = {
  version: string | null;
  rows: Row[];
  sums: { file: string; url: string } | null;
};

// The files a release carries for each system, in the order they are listed.
const FILES: Record<System, RegExp[]> = {
  linux: [/\.deb$/, /linux.*\.tar\.gz$/, /\.AppImage$/],
  windows: [/setup\.exe$/, /windows.*\.zip$/],
  macos: [/\.dmg$/, /macos.*\.zip$/],
};

type Asset = { name: string; url: string; size: number };

function asset(value: unknown): Asset | null {
  if (typeof value !== 'object' || value === null) return null;
  if (!('name' in value) || !('browser_download_url' in value) || !('size' in value)) return null;
  const { name, browser_download_url: url, size } = value;
  if (typeof name !== 'string' || typeof url !== 'string' || typeof size !== 'number') return null;
  return url.startsWith(`${SOURCE_URL}/releases/download/`) ? { name, url, size } : null;
}

// Takes GitHub's answer as it came. A system with no file, or no usable answer at all, gets the release page.
export function downloadsFrom(release: unknown): Downloads {
  const found = typeof release === 'object' && release !== null ? release : {};
  const tag = 'tag_name' in found && typeof found.tag_name === 'string' ? found.tag_name : null;
  const assets =
    'assets' in found && Array.isArray(found.assets)
      ? found.assets.map(asset).filter((entry) => entry !== null)
      : [];

  let real = 0;
  const rows = SYSTEMS.flatMap((system): Row[] => {
    const files = FILES[system].flatMap((pattern) => assets.filter((entry) => pattern.test(entry.name)));
    real += files.length;
    if (!files.length) return [{ system, file: 'latest release page', url: RELEASES_URL, size: null }];
    return files.map((entry) => ({ system, file: entry.name, url: entry.url, size: entry.size }));
  });
  const sums = assets.find((entry) => entry.name === 'SHA256SUMS.txt');

  return {
    version: real && tag ? tag.replace(/^v/, '') : null,
    rows,
    sums: sums ? { file: sums.name, url: sums.url } : null,
  };
}

// The rows to print: one system or all of them, the visitor's own first.
export function rowsFor({ rows }: Downloads, only: System | null, own: System | null): Row[] {
  return rows
    .filter((row) => !only || row.system === only)
    .sort((a, b) => Number(b.system === own) - Number(a.system === own));
}

// Null for phones, tablets and systems templebash is not built for.
export function detectSystem(userAgent: string, touchPoints: number): System | null {
  if (/Android|iPhone|iPad|iPod|Mobile|CrOS/.test(userAgent)) return null;
  if (userAgent.includes('Windows')) return 'windows';
  // An iPad asking for the desktop site calls itself a Mac.
  if (userAgent.includes('Macintosh')) return touchPoints > 1 ? null : 'macos';
  return userAgent.includes('Linux') ? 'linux' : null;
}

// Megabytes of 1024 * 1024, as GitHub's release page counts them.
export function formatSize(bytes: number): string {
  return `${(bytes / 1_048_576).toFixed(1)} MB`;
}
