// Refreshes public/art and the icon from the design library: pnpm sync-art
import { copyFileSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { GALLERY_PIECES, SMALL_PIECES, WIDE_PIECES } from '../lib/pieces.ts';

const site = new URL('../', import.meta.url);
const library = new URL('../docs/design-system/art/', site);
const out = new URL('public/art/', site);

rmSync(out, { recursive: true, force: true });
mkdirSync(new URL('pieces/', out), { recursive: true });
copyFileSync(new URL('palettes.json', library), new URL('palettes.json', out));

const gallery = GALLERY_PIECES.flatMap((piece) => [piece.wide, piece.small]);

for (const id of new Set([...WIDE_PIECES, ...SMALL_PIECES, ...gallery])) {
  const { name, columns, rows, frame_ms, lines, roles, frames } = JSON.parse(
    readFileSync(new URL(`pieces/${id}.json`, library), 'utf8'),
  );
  const piece = { name, columns, rows, frame_ms, lines, roles, frames };
  writeFileSync(new URL(`pieces/${id}.json`, out), JSON.stringify(piece));
}

copyFileSync(new URL('../packaging/icon/templebash.svg', site), new URL('app/icon.svg', site));
