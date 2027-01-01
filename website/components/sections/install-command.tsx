'use client';

// Commands with a copy button. Where the browser refuses the clipboard, they are selected instead.
import { useEffect, useRef, useState } from 'react';
import styles from './install-command.module.css';

const SHOWN_MS = 2000;

export function Command({ what, lines, prompt = '$' }: { what: string; lines: readonly string[]; prompt?: '$' | '>' }) {
  const [state, setState] = useState<'ready' | 'copied' | 'selected'>('ready');
  const code = useRef<HTMLElement>(null);
  const timer = useRef(0);

  useEffect(() => () => window.clearTimeout(timer.current), []);

  async function copy() {
    window.clearTimeout(timer.current);
    try {
      // Missing on a page without https, which throws here as a refusal does.
      await navigator.clipboard.writeText(lines.join('\n'));
      setState('copied');
      timer.current = window.setTimeout(() => setState('ready'), SHOWN_MS);
    } catch {
      if (code.current) window.getSelection()?.selectAllChildren(code.current);
      setState('selected');
    }
  }

  return (
    <div className={styles.command}>
      <pre>
        <code ref={code}>
          {lines.map((line, index) => (
            <span key={line} data-prompt={prompt}>
              {line}
              {index < lines.length - 1 ? '\n' : ''}
            </span>
          ))}
        </code>
      </pre>
      <button type="button" className={styles.copy} aria-label={`Copy ${what}`} onClick={copy} data-needs-script>
        {state === 'copied' ? 'Copied' : 'Copy'}
      </button>
      <p role="status" className={state === 'selected' ? styles.refused : 'sr'}>
        {state === 'copied' && 'Copied'}
        {state === 'selected' && 'Your browser did not let the page copy. The text is selected: copy it yourself.'}
      </p>
    </div>
  );
}
