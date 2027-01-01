'use client';

import { useEffect, useState } from 'react';
import { INSTALL_URL } from '../lib/links.ts';
import { detectSystem, formatSize, rowsFor, type Downloads } from '../lib/release.ts';
import { SYSTEM_NAMES } from '../lib/system.ts';
import { ScrollArea } from './scroll.tsx';
import { ShellPrompt } from './shell-prompt.tsx';
import { useTerminal, type Printout as Print } from './terminal.tsx';

// What /download prints, above the prompt.
export function Printout({ downloads }: { downloads: Downloads }) {
  const { printout } = useTerminal();
  return printout && <Table key={printout.id} downloads={downloads} print={printout} />;
}

function Table({ downloads, print }: { downloads: Downloads; print: Print }) {
  const { printoutElement, closePrintout } = useTerminal();
  // Only ever rendered in the browser, after a command.
  const [own] = useState(() => detectSystem(navigator.userAgent, navigator.maxTouchPoints));
  const name = downloads.version ? `templebash ${downloads.version}` : 'templebash, latest release';

  useEffect(() => {
    if (print.focus) printoutElement.current?.focus({ preventScroll: true });
  }, [print.focus, printoutElement]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      // The menu and the prompt take their own Escape first.
      if (event.key === 'Escape' && !event.defaultPrevented) closePrintout();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  });

  return (
    <ScrollArea
      ref={printoutElement}
      className="printout"
      contentClassName="printout-content"
      role="region"
      tabIndex={-1}
      aria-labelledby="h-download"
    >
      <p className="echo">
        <ShellPrompt />
        {print.only ? `/download ${print.only}` : '/download'}
      </p>
      <div className="box downloads">
        <h2 id="h-download">{name}</h2>
        <button type="button" className="shut" aria-label="Close the download table" onClick={closePrintout}>
          <b>esc</b> close
        </button>
        <ScrollArea axis="x" className="table-scroll">
          <table role="table">
            <caption className="sr">Files of {name}</caption>
            <thead role="rowgroup">
              <tr role="row">
                <th role="columnheader" scope="col" className="os">
                  System
                </th>
                <th role="columnheader" scope="col" className="file">
                  File
                </th>
                <th role="columnheader" scope="col" className="size">
                  Size
                </th>
                <th className="go" aria-hidden="true">
                  Link
                </th>
              </tr>
            </thead>
            <tbody role="rowgroup">
              {rowsFor(downloads, print.only, own).map((row) => (
                <tr role="row" key={`${row.system} ${row.file}`} className={row.system === own ? 'own' : undefined}>
                  <td role="cell" className="os">
                    <span className="mark" aria-hidden="true">
                      {row.system === own ? '›' : ' '}
                    </span>
                    {SYSTEM_NAMES[row.system]}
                    {row.system === own && <span className="sr">, your system</span>}
                  </td>
                  <td role="cell" className="file">
                    <a href={row.url}>{row.file}</a>
                  </td>
                  <td role="cell" className="size">
                    {row.size !== null && formatSize(row.size)}
                  </td>
                  {/* A second way to the same file for the pointer only, so it is hidden from the rest. */}
                  <td className="go" aria-hidden="true">
                    <a href={row.url} tabIndex={-1}>
                      ↓
                    </a>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </ScrollArea>
        {downloads.sums && (
          <p className="sums">
            checksums: <a href={downloads.sums.url}>{downloads.sums.file}</a>
          </p>
        )}
      </div>
      <p className="unsigned">
        The files are not signed, so Windows and macOS warn you the first time. <a href={INSTALL_URL}>How to install</a>
      </p>
    </ScrollArea>
  );
}
