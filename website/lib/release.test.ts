import assert from 'node:assert/strict';
import { test } from 'node:test';
import { detectSystem, downloadsFrom, rowsFor } from './release.ts';

const file = (name: string) => ({
  name,
  size: 1,
  browser_download_url: `https://github.com/imhasnainizhar/templebash/releases/download/v1.0.0/${name}`,
});

// In the order GitHub sends them, which is not the order of the table.
const release = {
  tag_name: 'v1.0.0',
  assets: [
    'SHA256SUMS.txt',
    'templebash-1.0.0-linux-x86_64.tar.gz',
    'templebash-1.0.0-macos-universal.dmg',
    'templebash-1.0.0-macos-universal.zip',
    'templebash-1.0.0-windows-x86_64-setup.exe',
    'templebash-1.0.0-windows-x86_64.zip',
    'templebash-1.0.0-x86_64.AppImage',
    'templebash_1.0.0_amd64.deb',
    'templebash-1.0.0-source.tar.gz',
  ].map(file),
};

const short = (name: string) => name.replace(/^templebash.*?(setup\.exe|\.deb|\.tar\.gz|\.AppImage|\.zip|\.dmg)$/, '$1');

test("the visitor's system comes first, and unknown files are not rows", () => {
  const downloads = downloadsFrom(release);
  assert.equal(downloads.version, '1.0.0');
  assert.equal(downloads.sums?.file, 'SHA256SUMS.txt');
  assert.deepEqual(
    rowsFor(downloads, null, 'windows').map((row) => `${row.system} ${short(row.file)}`),
    [
      'windows setup.exe',
      'windows .zip',
      'linux .deb',
      'linux .tar.gz',
      'linux .AppImage',
      'macos .dmg',
      'macos .zip',
    ],
  );
});

test('with no release to read, each system links to the release page without a size', () => {
  for (const answer of [null, { message: 'API rate limit exceeded' }, { tag_name: 'v2.0.0', assets: [] }]) {
    const downloads = downloadsFrom(answer);
    assert.equal(downloads.version, null);
    assert.deepEqual(
      downloads.rows.map((row) => [row.system, row.url, row.size]),
      ['linux', 'windows', 'macos'].map((system) => [
        system,
        'https://github.com/imhasnainizhar/templebash/releases/latest',
        null,
      ]),
    );
  }
});

test('a phone is not taken for the desktop system its name contains', () => {
  assert.equal(detectSystem('Mozilla/5.0 (Linux; Android 14; Pixel 8) Mobile Safari', 5), null);
  assert.equal(detectSystem('Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) Mobile', 5), null);
  assert.equal(detectSystem('Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) Safari', 5), null);
  assert.equal(detectSystem('Mozilla/5.0 (X11; Linux x86_64) Firefox/128.0', 0), 'linux');
});
