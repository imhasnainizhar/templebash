// What works for each agent. On a phone every agent becomes its own short list.
import { SUPPORT } from '../../lib/agents.ts';
import { LIMITS_URL } from '../../lib/install.ts';
import styles from './agent-table.module.css';

const COLUMNS = [
  ['plugins', 'Plugins'],
  ['mcp', 'MCP servers'],
  ['skills', 'Skills'],
] as const;

function Value({ value }: { value: string }) {
  if (value.startsWith('yes')) {
    return (
      <>
        <b className={styles.yes}>yes</b>
        {value.slice(3)}
      </>
    );
  }
  // Done in the agent itself, not here.
  return value.startsWith('in ') ? <span className={styles.there}>{value}</span> : value;
}

export function AgentTable() {
  return (
    <table className={styles.table} role="table">
      <caption className="sr">What works for each agent</caption>
      <thead role="rowgroup">
        <tr role="row">
          <th role="columnheader" scope="col" className={styles.agent}>
            Agent
          </th>
          {COLUMNS.map(([key, name]) => (
            <th key={key} role="columnheader" scope="col" className={styles[key]}>
              {name}
            </th>
          ))}
        </tr>
      </thead>
      {SUPPORT.map(({ tried, agents }) => (
        <tbody key={tried ?? 'plain'} role="rowgroup">
          {tried && (
            <tr role="row" className={styles.group}>
              <th role="rowheader" scope="rowgroup" colSpan={4}>
                {tried}
              </th>
            </tr>
          )}
          {agents.map((row) => (
            <tr role="row" key={row.agent} className={styles.row}>
              <th role="rowheader" scope="row">
                {row.agent}
              </th>
              {COLUMNS.map(([key, name]) => (
                <td role="cell" key={key} data-label={name}>
                  {/* One box, so the phone's two columns keep the words together. */}
                  <span>
                    <Value value={row[key]} />
                  </span>
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      ))}
    </table>
  );
}

// The limits that a table cell cannot hold.
export function AgentNotes() {
  return (
    <ul className={styles.notes}>
      <li>
        Marketplaces, checking a server and signing in to it work for Claude Code and Codex. Turning a server on or
        off works for Codex. For the other agents, the screen says where to do it.
      </li>
      <li>
        templebash drives the agents on your computer. The setup can install Claude Code; you install the others
        yourself.
      </li>
      <li>
        These screens have not been tried by hand on any system yet. <a href={LIMITS_URL}>Known limits</a>
      </li>
    </ul>
  );
}
