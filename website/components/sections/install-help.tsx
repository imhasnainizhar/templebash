'use client';

import { GUIDE_URL, SOURCE_URL } from '../../lib/links.ts';
import { LICENSE_URL, LIMITS_URL } from '../../lib/install.ts';
import type { Downloads } from '../../lib/release.ts';
import { SYSTEM_NAMES, SYSTEMS } from '../../lib/system.ts';
import { Section } from '../section.tsx';
import { useTerminal } from '../terminal.tsx';
import { Tabs } from './agent-tabs.tsx';
import styles from './install-help.module.css';
import { InstallSteps } from './install-steps.tsx';

const TABS = SYSTEMS.map((id) => ({ id, name: SYSTEM_NAMES[id] }));

export function InstallHelp({ downloads }: { downloads: Downloads }) {
  const { installSystem, setInstallSystem } = useTerminal();
  const version = downloads.version ? ` ${downloads.version}` : '';
  return (
    <Section
      id="install"
      title="Install templebash"
      line={`templebash${version} runs on Linux, Windows 10 22H2 or later and macOS 13 or later. Free and open source, MIT.`}
    >
      {/* Null before the system is known, and on phones. */}
      <Tabs label="System" tabs={TABS} selected={installSystem ?? 'linux'} onSelect={setInstallSystem}>
        {(system) => <InstallSteps system={system} downloads={downloads} />}
      </Tabs>
      <footer className={styles.end}>
        <a href={GUIDE_URL}>guide</a>
        <a href={SOURCE_URL}>source</a>
        <a href={LICENSE_URL}>license MIT</a>
        <a href={LIMITS_URL}>known limits</a>
      </footer>
    </Section>
  );
}
