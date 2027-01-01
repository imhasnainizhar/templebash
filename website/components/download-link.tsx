'use client';

import type { ComponentProps } from 'react';
import { RELEASES_URL } from '../lib/links.ts';
import type { System } from '../lib/system.ts';
import { useTerminal } from './terminal.tsx';

// Without script this is a plain link to the release. With it, the terminal prints the files instead.
export function DownloadLink({ system = null, ...props }: ComponentProps<'a'> & { system?: System | null }) {
  const { download } = useTerminal();
  return (
    <a
      {...props}
      href={RELEASES_URL}
      onClick={(event) => {
        // A click meant for a new tab or window still goes to the release page.
        if (event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
        event.preventDefault();
        download(system);
      }}
    />
  );
}
