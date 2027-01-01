// The files the install steps name, and the links around them (docs/install.md).
import { INSTALL_URL, RELEASES_URL, SOURCE_URL } from './links.ts';
import type { Downloads } from './release.ts';
import type { System } from './system.ts';

export const LIMITS_URL = `${SOURCE_URL}/blob/main/docs/known-limits.md`;
export const LICENSE_URL = `${SOURCE_URL}/blob/main/LICENSE`;
export const CHECK_URL = `${INSTALL_URL}#check-your-download`;
export const BUILD_URL = `${INSTALL_URL}#build-from-source`;

export type FileKind = 'deb' | 'tar' | 'appimage' | 'setup' | 'zip' | 'dmg' | 'maczip';

const FILES: Record<FileKind, { system: System; match: RegExp; name(version: string): string }> = {
  deb: { system: 'linux', match: /\.deb$/, name: (v) => `templebash_${v}_amd64.deb` },
  tar: { system: 'linux', match: /linux.*\.tar\.gz$/, name: (v) => `templebash-${v}-linux-x86_64.tar.gz` },
  appimage: { system: 'linux', match: /\.AppImage$/, name: (v) => `templebash-${v}-x86_64.AppImage` },
  setup: { system: 'windows', match: /setup\.exe$/, name: (v) => `templebash-${v}-windows-x86_64-setup.exe` },
  zip: { system: 'windows', match: /windows.*\.zip$/, name: (v) => `templebash-${v}-windows-x86_64.zip` },
  dmg: { system: 'macos', match: /\.dmg$/, name: (v) => `templebash-${v}-macos-universal.dmg` },
  maczip: { system: 'macos', match: /macos.*\.zip$/, name: (v) => `templebash-${v}-macos-universal.zip` },
};

export type InstallFile = { name: string; url: string; size: number | null };

// The release's own file; without one, the documented name and the release page.
export function installFile({ rows, version }: Downloads, kind: FileKind): InstallFile {
  const { system, match, name } = FILES[kind];
  const row = rows.find((found) => found.system === system && match.test(found.file));
  return row
    ? { name: row.file, url: row.url, size: row.size }
    : { name: name(version ?? '1.1.0'), url: RELEASES_URL, size: null };
}
