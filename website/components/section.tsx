import type { ReactNode } from 'react';
import type { SectionId } from '../lib/sections.ts';
import styles from './section.module.css';
import { ShellPrompt } from './shell-prompt.tsx';

// A section below the opener: the command that opens it, its heading, one line, then its content.
export function Section({
  id,
  title,
  line,
  children,
}: {
  id: SectionId;
  title: string;
  line: ReactNode;
  children?: ReactNode;
}) {
  return (
    <section id={id} className={styles.section} aria-labelledby={`${id}-title`}>
      <p className={styles.echo}>
        <ShellPrompt />/{id}
      </p>
      {/* Focused by the command that scrolls here. */}
      <h2 id={`${id}-title`} className={styles.title} tabIndex={-1}>
        {title}
      </h2>
      <p className={styles.line}>{line}</p>
      {children && <div className={styles.body}>{children}</div>}
    </section>
  );
}
