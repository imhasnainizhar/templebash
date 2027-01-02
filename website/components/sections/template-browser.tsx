'use client';

import { useMemo, useRef, useState, type CSSProperties } from 'react';
import type { Piece } from '../../lib/tbart.ts';
import { TEMPLATES, type TemplateId } from '../../lib/templates.ts';
import { themeName, type Theme } from '../../lib/themes.ts';
import { ScrollArea } from '../scroll.tsx';
import { useTerminal } from '../terminal.tsx';
import { PieceCanvas, useJson, useMedia, useNear } from './gallery-canvas.tsx';
import styles from './templates.module.css';

const SIZES = [
  { size: 'large', name: 'Large', columns: 200 },
  { size: 'wide', name: 'Wide', columns: 112 },
  { size: 'medium', name: 'Medium', columns: 76 },
  { size: 'small', name: 'Small', columns: 44 },
] as const;

type Size = (typeof SIZES)[number]['size'];

type View = { columns: number; rows: number[]; fills: [column: number, row: number, width: number][] };

// public/art/templates: each row once, then which rows make every theme's four sizes.
type TemplateFile = {
  table: [line: string, roles: string][];
  views: Record<Theme, Record<Size, View>>;
};

function isTemplateFile(value: unknown): value is TemplateFile {
  return (
    typeof value === 'object' &&
    value !== null &&
    'table' in value &&
    Array.isArray(value.table) &&
    'views' in value &&
    typeof value.views === 'object' &&
    value.views !== null &&
    'midnight' in value.views
  );
}

type Still = { columns: number; rows: number; text: string };

// A terminal's cell is twice as high as wide: this keeps a drawing's shape in any frame.
function shape(columns: number, rows: number): CSSProperties & Record<'--cols' | '--rows', number> {
  return { '--cols': columns, '--rows': rows };
}

export function TemplateBrowser({ first, still }: { first: TemplateId; still: { wide: Still; small: Still } }) {
  const { theme, say } = useTerminal();
  const [chosen, setChosen] = useState<TemplateId>(first);
  const [asked, setAsked] = useState<Size | null>(null);
  const [drawn, setDrawn] = useState(false);
  const frame = useRef<HTMLDivElement>(null);
  const near = useNear(frame);
  const phone = useMedia('(max-width: 699px)');
  const narrow = useMedia('(max-width: 999px)');
  const size = asked ?? (phone ? 'small' : narrow ? 'medium' : 'wide');

  const file = useJson(near ? `/art/templates/${chosen}.json` : null, isTemplateFile, () =>
    say('That template did not load. Choose another.'),
  );
  const template = TEMPLATES.find(({ id }) => id === chosen) ?? TEMPLATES[0];

  const view = file?.views[theme][size];
  const piece = useMemo((): Piece | null => {
    if (!file || !view) return null;
    const rows = view.rows.map((index) => file.table[index] ?? (['', ''] as const));
    return {
      name: chosen,
      columns: view.columns,
      rows: rows.length,
      lines: rows.map(([line]) => line),
      roles: rows.map(([, roles]) => roles),
    };
    // `chosen` changes before its file arrives; the old drawing stays until then.
  }, [file, view]);

  return (
    <>
      <div className={styles.layout}>
        <fieldset className={styles.list}>
          <legend>{TEMPLATES.length} templates</legend>
          <ScrollArea className={styles.scroll}>
            {TEMPLATES.map(({ id, name }) => (
              <label key={id} className={styles.item}>
                <input
                  type="radio"
                  name="template"
                  value={id}
                  checked={chosen === id}
                  onChange={() => setChosen(id)}
                />
                <span>{name}</span>
              </label>
            ))}
          </ScrollArea>
        </fieldset>

        <div className={styles.preview}>
          <div className={styles.bar}>
            <p className={styles.about}>{template.note}</p>
            <fieldset className={styles.sizes}>
              <legend className="sr">Size</legend>
              {SIZES.map((option) => (
                <label key={option.size}>
                  <input
                    type="radio"
                    name="template-size"
                    value={option.size}
                    checked={size === option.size}
                    onChange={() => setAsked(option.size)}
                  />
                  <span>{option.name}</span>
                </label>
              ))}
            </fieldset>
          </div>

          <div className={styles.window}>
            <p className={styles.label} aria-hidden="true">
              {template.name}
            </p>
            <p className={styles.note} aria-hidden="true">
              {SIZES.find((option) => option.size === size)?.columns} columns
              {template.moves && <span className={styles.moves}>, moves in the app</span>}
            </p>
            <div ref={frame} className={styles.screen}>
              {!drawn &&
                (['wide', 'small'] as const).map((at) => (
                  <div
                    key={at}
                    className={`${styles.fit} ${styles[at]}`}
                    style={shape(still[at].columns, still[at].rows)}
                    aria-hidden="true"
                  >
                    <pre>{still[at].text}</pre>
                  </div>
                ))}
              <div className={styles.fit} style={shape(piece?.columns ?? 112, piece?.rows ?? 30)}>
                {piece &&
                  view?.fills.map(([column, row, width]) => (
                    <span
                      key={`${column}:${row}`}
                      className={styles.fill}
                      style={{
                        left: `${(100 * column) / piece.columns}%`,
                        top: `${(100 * row) / piece.rows}%`,
                        width: `${(100 * width) / piece.columns}%`,
                        height: `${100 / piece.rows}%`,
                      }}
                    />
                  ))}
                <PieceCanvas
                  piece={piece}
                  theme={theme}
                  onDrawn={() => setDrawn(true)}
                  role="img"
                  aria-label={`The ${template.name} start screen, ${size} size, in the ${themeName(theme)} theme. ${template.note}${
                    template.boxes.length ? ` Boxes: ${template.boxes.join(', ')}.` : ''
                  }`}
                />
              </div>
            </div>
          </div>
        </div>
      </div>
      <p className={styles.after}>The values are samples. Move, resize and rewrite any piece in Settings, Layout.</p>
    </>
  );
}
