'use client';

import { AGENT_SCREENS, type AgentScreen as Screen } from '../../lib/agents.ts';
import { Section } from '../section.tsx';
import { useTerminal } from '../terminal.tsx';
import { AgentScreen } from './agent-screen.tsx';
import { AgentNotes, AgentTable } from './agent-table.tsx';
import { Tabs } from './agent-tabs.tsx';
import styles from './agent-tools.module.css';

const TABS = AGENT_SCREENS.map(({ id }) => ({ id, name: `/${id}` }));

export function AgentTools() {
  const { agentScreen, setAgentScreen } = useTerminal();
  return (
    <Section
      id="agents"
      title="Plugins, MCP servers and skills of your agents"
      line="/plugins, /mcp and /skills turn the view you typed them in into a screen for the coding agents on your computer. What works differs by agent."
    >
      <div className={styles.columns}>
        <div className={styles.screens}>
          <Tabs<Screen['id']> label="Screens" tabs={TABS} selected={agentScreen} onSelect={setAgentScreen} sameHeight>
            {(id) => AGENT_SCREENS.map((screen) => screen.id === id && <AgentScreen key={id} screen={screen} />)}
          </Tabs>
        </div>
        <div className={styles.table}>
          <AgentTable />
        </div>
        <div className={styles.notes}>
          <AgentNotes />
        </div>
      </div>
    </Section>
  );
}
