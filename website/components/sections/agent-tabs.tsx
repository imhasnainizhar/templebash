'use client';

// Tabs with their panels, used by the agents and install sections. Every panel is in the page, so
// without script they all read one under the other and the tabs are gone.
import { useId, type KeyboardEvent, type ReactNode } from 'react';
import styles from './agent-tabs.module.css';

const NO_SCRIPT =
  '[data-tablist]{display:none!important}[data-tabpanel]{display:block!important;visibility:visible!important;grid-area:auto!important;margin-bottom:48px}[data-tabheading]{position:static!important;width:auto!important;height:auto!important;clip-path:none!important}[data-needs-script]{display:none!important}';

export function Tabs<Id extends string>({
  label,
  tabs,
  selected,
  onSelect,
  sameHeight,
  children,
}: {
  label: string;
  tabs: readonly { id: Id; name: string }[];
  selected: Id;
  onSelect(id: Id): void;
  // Keeps the tallest panel's height, so nothing below moves on a switch.
  sameHeight?: boolean;
  children(id: Id): ReactNode;
}) {
  const base = useId();

  function onKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    const at = tabs.findIndex((tab) => tab.id === selected);
    const to = { ArrowRight: at + 1, ArrowLeft: at - 1, Home: 0, End: tabs.length - 1 }[event.key];
    if (to === undefined) return;
    const next = tabs[(to + tabs.length) % tabs.length];
    if (!next) return;
    event.preventDefault();
    onSelect(next.id);
    document.getElementById(`${base}-${next.id}-tab`)?.focus();
  }

  return (
    <div>
      <noscript>
        <style>{NO_SCRIPT}</style>
      </noscript>
      <div className={styles.list} role="tablist" aria-label={label} data-tablist onKeyDown={onKeyDown}>
        {tabs.map(({ id, name }) => (
          <button
            key={id}
            type="button"
            className={styles.tab}
            role="tab"
            id={`${base}-${id}-tab`}
            aria-controls={`${base}-${id}`}
            aria-selected={id === selected}
            tabIndex={id === selected ? 0 : -1}
            onClick={() => onSelect(id)}
          >
            {name}
          </button>
        ))}
      </div>
      <div className={sameHeight ? styles.stacked : undefined}>
        {tabs.map(({ id, name }) => (
          <div
            key={id}
            className={styles.panel}
            role="tabpanel"
            id={`${base}-${id}`}
            aria-labelledby={`${base}-${id}-tab`}
            data-tabpanel
            data-selected={id === selected || undefined}
            tabIndex={0}
          >
            <h3 className={styles.heading} data-tabheading>
              {name}
            </h3>
            {children(id)}
          </div>
        ))}
      </div>
    </div>
  );
}
