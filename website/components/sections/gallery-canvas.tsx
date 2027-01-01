'use client';

// What the /gallery and /templates previews share: a canvas that plays one drawing, and the hooks
// that decide when to fetch it.
import { useEffect, useRef, useState, useSyncExternalStore, type ComponentProps, type RefObject } from 'react';
import { play, type Piece, type Player } from '../../lib/tbart.ts';
import { PALETTES, type Theme } from '../../lib/themes.ts';

// True once the element has come near the window, and from then on.
export function useNear(element: RefObject<Element | null>): boolean {
  const [near, setNear] = useState(false);
  useEffect(() => {
    if (!element.current) return;
    const observer = new IntersectionObserver(
      (entries) => {
        if (!entries.some((entry) => entry.isIntersecting)) return;
        setNear(true);
        observer.disconnect();
      },
      { rootMargin: '300px' },
    );
    observer.observe(element.current);
    return () => observer.disconnect();
  }, [element]);
  return near;
}

export function useMedia(query: string): boolean {
  return useSyncExternalStore(
    (changed) => {
      const list = window.matchMedia(query);
      list.addEventListener('change', changed);
      return () => list.removeEventListener('change', changed);
    },
    () => window.matchMedia(query).matches,
    () => false,
  );
}

// The JSON at `url`. While the next one loads, and if it fails, the last one stays.
export function useJson<T>(url: string | null, is: (value: unknown) => value is T, failed: () => void): T | null {
  const [loaded, setLoaded] = useState<T | null>(null);
  useEffect(() => {
    if (!url) return;
    let alive = true;
    fetch(url)
      .then((response): Promise<unknown> => (response.ok ? response.json() : Promise.resolve(null)))
      .then((value) => {
        if (!is(value)) throw new Error(`no data: ${url}`);
        if (alive) setLoaded(() => value);
      })
      .catch(() => {
        if (alive) failed();
      });
    return () => {
      alive = false;
    };
    // `is` and `failed` do the same on every render.
  }, [url]);
  return loaded;
}

// Draws `piece` in the theme's colours. It moves only on screen and with motion allowed.
export function PieceCanvas({
  piece,
  theme,
  onDrawn,
  ...props
}: Omit<ComponentProps<'canvas'>, 'ref'> & { piece: Piece | null; theme: Theme; onDrawn(): void }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const player = useRef<Player>(null);
  const latestTheme = useRef(theme);

  useEffect(
    () => () => {
      player.current?.destroy();
      player.current = null;
    },
    [],
  );

  useEffect(() => {
    const element = canvas.current;
    if (!piece || !element) return;
    if (player.current) player.current.setPiece(piece);
    else player.current = play(element, piece, { palette: PALETTES[latestTheme.current], cellRatio: 2 });
    if (!player.current) return;
    let alive = true;
    // A still in text stays until the font is in and the canvas has drawn with it.
    void document.fonts.load(`16px ${getComputedStyle(element).fontFamily}`).then(() => {
      if (alive) onDrawn();
    });
    return () => {
      alive = false;
    };
  }, [piece]);

  useEffect(() => {
    latestTheme.current = theme;
    player.current?.setPalette(PALETTES[theme]);
  }, [theme]);

  return <canvas {...props} ref={canvas} />;
}
