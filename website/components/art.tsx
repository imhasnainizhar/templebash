'use client';

import { useEffect, useRef, useState, type ReactNode } from 'react';
import { SMALL_PIECES, WIDE_PIECES, type PieceId } from '../lib/pieces.ts';
import { isPiece, type Piece, type Player } from '../lib/tbart.ts';
import { PALETTES } from '../lib/themes.ts';
import { useTerminal } from './terminal.tsx';

async function loadPiece(id: PieceId): Promise<Piece> {
  const response = await fetch(`/art/pieces/${id}.json`);
  const piece: unknown = response.ok ? await response.json() : null;
  if (!isPiece(piece)) throw new Error(`no art: ${id}`);
  return piece;
}

// Phones and short windows show the small scenes. globals.css sizes the box with the same queries.
const SMALL_ART = [
  '(max-width: 699px)',
  '(max-height: 480px) and (min-width: 560px) and (orientation: landscape)',
  '(max-height: 560px) and (min-width: 560px) and (max-width: 999px) and (orientation: landscape)',
].join(', ');

const title = (piece: Piece) => piece.name.replace(/ (large|small|full)$/, '').toLowerCase();

// The moving scene. The children are its first frame as text, shown until the canvas can draw.
export function Art({ children }: { children: ReactNode }) {
  const { theme, art, say } = useTerminal();
  const canvas = useRef<HTMLCanvasElement>(null);
  const player = useRef<Player>(null);
  const latestTheme = useRef(theme);
  const [shown, setShown] = useState<string | null>(null);

  useEffect(() => {
    latestTheme.current = theme;
    player.current?.setPalette(PALETTES[theme]);
  }, [theme]);

  // Runs once: `say` and `art` only reach setters and refs.
  useEffect(() => {
    let alive = true;
    let scene = 0;
    let latest = 0;
    // A piece asked for by name stays until /art moves on.
    let asked: PieceId | null = null;
    const small = window.matchMedia(SMALL_ART);

    async function show(): Promise<string> {
      const list = small.matches ? SMALL_PIECES : WIDE_PIECES;
      const id = asked ?? list[scene % list.length] ?? 'night-train';
      const request = ++latest;
      const [piece, { play }] = await Promise.all([loadPiece(id), import('../lib/tbart.ts')]);
      const element = canvas.current;
      if (!alive || !element || request !== latest) return title(piece);
      if (player.current) player.current.setPiece(piece);
      else player.current = play(element, piece, { palette: PALETTES[latestTheme.current], cellRatio: 2 });
      if (!player.current) throw new Error('no canvas');
      // The text stays until the font is in and the canvas has drawn with it.
      await document.fonts.load(`16px ${getComputedStyle(element).fontFamily}`);
      if (alive) setShown(title(piece));
      return title(piece);
    }

    const failed = () => {
      if (alive) say('The moving art did not load. The rest of the page works.');
    };
    const onSize = () => void show().catch(failed);

    show().then(() => {
      if (!alive) return;
      art.current = {
        next() {
          asked = null;
          scene += 1;
          return show();
        },
        show(piece) {
          asked = piece;
          return show();
        },
      };
      small.addEventListener('change', onSize);
    }, failed);

    return () => {
      alive = false;
      art.current = null;
      small.removeEventListener('change', onSize);
      player.current?.destroy();
      player.current = null;
    };
  }, []);

  return (
    <div className="art">
      {shown === null && children}
      <canvas
        ref={canvas}
        role="img"
        aria-label={shown ? `Moving text art: ${shown}` : 'Text art of a night train crossing under a moon'}
      />
    </div>
  );
}
