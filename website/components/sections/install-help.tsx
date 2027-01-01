import type { Downloads } from '../../lib/release.ts';
import { Section } from '../section.tsx';

export function InstallHelp({ downloads }: { downloads: Downloads }) {
  const version = downloads.version ? ` ${downloads.version}` : '';
  return (
    <Section
      id="install"
      title="Install templebash"
      line={`templebash${version} runs on Linux, Windows 10 22H2 or later and macOS 13 or later. Free and open source, MIT.`}
    />
  );
}
