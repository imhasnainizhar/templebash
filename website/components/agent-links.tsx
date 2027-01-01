'use client';

import { Fragment } from 'react';
import { AGENT_SCREENS } from '../lib/agents.ts';
import { useTerminal } from './terminal.tsx';

// The app's commands in the opener: each goes to the agents section and opens its own tab there.
export function AgentLinks() {
  const { setAgentScreen } = useTerminal();
  return (
    <p className="links">
      {AGENT_SCREENS.map(({ id }, index) => (
        <Fragment key={id}>
          {index > 0 && '  '}
          <a className="commands" href="#agents" onClick={() => setAgentScreen(id)}>
            <strong>/{id}</strong>
          </a>
        </Fragment>
      ))}
    </p>
  );
}
