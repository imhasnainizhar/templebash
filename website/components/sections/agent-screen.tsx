// One screen of the app drawn in text: the tabs in the top border, the list, the keys in the bottom
// one. It is a picture of the screen, so nothing in it can be pressed.
import type { CSSProperties } from 'react';
import type { AgentScreen as Screen, ScreenLine } from '../../lib/agents.ts';
import styles from './agent-screen.module.css';

const KEYS = [
  ['enter', 'open'],
  ['↑↓', 'move'],
  ['tab', 'next tab'],
  ['f5', 'refresh'],
] as const;

function Line({ line }: { line: ScreenLine }) {
  if (line.kind !== 'row') return <li className={styles[line.kind]}>{line.text}</li>;
  return (
    <li className={line.chosen ? `${styles.row} ${styles.chosen}` : styles.row}>
      <span className={line.about ? undefined : styles.whole}>{line.label}</span>
      {line.about && <span className={styles.about}>{line.about}</span>}
      {line.note && <span className={styles.note}>{line.note}</span>}
    </li>
  );
}

export function AgentScreen({ screen }: { screen: Screen }) {
  // The second column starts after the longest name that has one, as in the app.
  const name = Math.max(...screen.lines.map((line) => (line.kind === 'row' && line.about ? line.label.length : 0)));
  return (
    <figure className={styles.figure}>
      <div className={styles.screen} style={{ '--name': `${name}ch` } as CSSProperties}>
        <p className={styles.bar}>
          <b>{screen.title}</b>
          {screen.tabs.map((tab) => (
            <span key={tab} className={tab === screen.shown ? styles.shown : undefined}>
              {tab}
            </span>
          ))}
        </p>
        <ul className={styles.lines}>
          {screen.lines.map((line, index) => (
            <Line key={index} line={line} />
          ))}
        </ul>
        <p className={styles.keys}>
          <span>
            <b>esc</b> {screen.back}
          </span>
          {KEYS.map(([key, does]) => (
            <span key={key}>
              <b>{key}</b> {does}
            </span>
          ))}
        </p>
      </div>
      <figcaption className={styles.caption}>
        <span>{screen.does}</span>
        <span className={styles.example}>A drawing of the screen. The names in it are examples.</span>
      </figcaption>
    </figure>
  );
}
