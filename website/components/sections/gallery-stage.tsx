'use client';

import { useRef, useState } from 'react';
import { GALLERY_PIECES } from '../../lib/pieces.ts';
import { isPiece } from '../../lib/tbart.ts';
import { PALETTES, THEMES, themeName } from '../../lib/themes.ts';
import { useTerminal } from '../terminal.tsx';
import { PieceCanvas, useJson, useMedia, useNear } from './gallery-canvas.tsx';
import styles from './gallery.module.css';

// The start screen's colour dots, in its order.
const DOTS = ['faint', 'red', 'yellow', 'green', 'cyan', 'blue', 'magenta', 'fg'] as const;

type Still = { wide: string; small: string };

// One stage, and the two pickers that change what is on it.
export function GalleryStage({ still }: { still: Still }) {
  const { theme, setTheme, say } = useTerminal();
  const [chosen, setChosen] = useState<string>(GALLERY_PIECES[0].name);
  const [drawn, setDrawn] = useState(false);
  const stage = useRef<HTMLDivElement>(null);
  const near = useNear(stage);
  const phone = useMedia('(max-width: 699px)');

  const entry = GALLERY_PIECES.find(({ name }) => name === chosen) ?? GALLERY_PIECES[0];
  const id = phone ? entry.small : entry.wide;
  const piece = useJson(near ? `/art/pieces/${id}.json` : null, isPiece, () =>
    say('That piece did not load. Choose another.'),
  );

  return (
    <div className={styles.layout}>
      <div className={styles.stage}>
        <p className={styles.label} aria-hidden="true">
          {entry.name}
        </p>
        <p className={styles.note} aria-hidden="true">
          {themeName(theme)}
        </p>
        <div ref={stage} className={styles.screen}>
          {!drawn && (
            <>
              <pre className={styles.stillWide} aria-hidden="true">
                {still.wide}
              </pre>
              <pre className={styles.stillSmall} aria-hidden="true">
                {still.small}
              </pre>
            </>
          )}
          <PieceCanvas
            piece={piece}
            theme={theme}
            onDrawn={() => setDrawn(true)}
            role="img"
            aria-label={`Text art: ${entry.name}, in the ${themeName(theme)} theme`}
          />
        </div>
      </div>

      <div className={styles.pickers}>
        <fieldset className={styles.picker}>
          <legend>Theme</legend>
          <div className={styles.themes}>
            {THEMES.map((name) => {
              const palette = PALETTES[name];
              return (
                <label key={name} className={styles.theme} style={{ background: palette.bg, color: palette.fg }}>
                  <input
                    type="radio"
                    name="gallery-theme"
                    value={name}
                    checked={theme === name}
                    onChange={() => setTheme(name)}
                  />
                  <span className={styles.name}>{themeName(name)}</span>
                  <span className={styles.dots} aria-hidden="true">
                    {DOTS.map((dot) => (
                      <span key={dot} style={{ color: palette[dot] }}>
                        ●
                      </span>
                    ))}
                  </span>
                </label>
              );
            })}
          </div>
        </fieldset>

        <fieldset className={`${styles.picker} ${styles.art}`}>
          <legend>Moving art</legend>
          <div className={styles.pieces}>
            {GALLERY_PIECES.map(({ name }) => (
              <label key={name} className={styles.piece}>
                <input
                  type="radio"
                  name="gallery-piece"
                  value={name}
                  checked={chosen === name}
                  onChange={() => setChosen(name)}
                />
                <span>{name}</span>
              </label>
            ))}
          </div>
          <p className={styles.count}>{GALLERY_PIECES.length} of the 26 that move in the app.</p>
        </fieldset>
      </div>
    </div>
  );
}
