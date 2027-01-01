import { Art } from '../components/art.tsx';
import { Dock } from '../components/dock.tsx';
import { DownloadLink } from '../components/download-link.tsx';
import { GitHubLink } from '../components/github-link.tsx';
import { Logo } from '../components/logo.tsx';
import { PageScrollbar } from '../components/scroll.tsx';
import { AgentTools } from '../components/sections/agent-tools.tsx';
import { Gallery } from '../components/sections/gallery.tsx';
import { InstallHelp } from '../components/sections/install-help.tsx';
import { Templates } from '../components/sections/templates.tsx';
import { Stills } from '../components/stills.tsx';
import { TerminalProvider } from '../components/terminal.tsx';
import { getDownloads, getStars } from '../lib/github.ts';
import { GUIDE_URL } from '../lib/links.ts';
import type { System } from '../lib/system.ts';

const INSTALL: { system: System; os: string; files: string; label: string }[] = [
  { system: 'linux', os: 'Linux', files: '.deb .tar.gz .AppImage', label: 'Download for Linux: deb, tar.gz or AppImage' },
  { system: 'windows', os: 'Windows', files: 'setup.exe, 10 22H2+', label: 'Download for Windows 10 22H2 or newer: setup.exe' },
  { system: 'macos', os: 'macOS', files: '.dmg, 13+', label: 'Download for macOS 13 or newer: dmg' },
];

const AGENTS = ['Claude Code', 'Codex', 'Gemini CLI', 'Antigravity', 'Copilot CLI', 'Grok', 'Devin', 'Cursor'];

export const revalidate = 3600;

export default async function Page() {
  const [stars, downloads] = await Promise.all([getStars(), getDownloads()]);
  return (
    <TerminalProvider>
      <div className="tb">
        <header className="bar">
          <span className="brand">
            <Logo />
            <span className="name">templebash</span>
          </span>
          <nav aria-label="templebash">
            <a className="tab" href={GUIDE_URL}>
              Guide
            </a>
            <GitHubLink stars={stars} />
            <DownloadLink className="get">Download</DownloadLink>
          </nav>
        </header>

        <main>
          <div className="screen">
            <div className="left">
              <div className="lead">
                <h1>
                  <span>A terminal </span>
                  <span>you can make </span>
                  <span>beautiful</span>
                </h1>
                <p className="sub">
                  <span>without editing </span>
                  <span>config files.</span>
                </p>
              </div>
              <section className="box install" aria-labelledby="h-install">
                <h2 id="h-install">Install</h2>
                <ul>
                  {INSTALL.map(({ system, os, files, label }) => (
                    <li key={os}>
                      <DownloadLink system={system} aria-label={label}>
                        <b>{os}</b>
                        <span>{files}</span>
                        <i aria-hidden="true">↓</i>
                      </DownloadLink>
                    </li>
                  ))}
                </ul>
                <p className="note">
                  <span className="full">free and open source, </span>
                  <span className="short">free, </span>MIT
                </p>
              </section>
            </div>

            <Art>
              <Stills />
            </Art>

            <section className="box agents" aria-labelledby="h-agents">
              <h2 id="h-agents">Agents</h2>
              <p className="note">what works differs by agent</p>
              <div>
                <p>
                  <a className="commands" href="#agents">
                    <strong>/plugins  /mcp  /skills</strong>
                  </a>
                </p>
                <p className="dimline">one place for plugins and MCP</p>
              </div>
              <div>
                <ul className="names">
                  {AGENTS.map((agent) => (
                    <li key={agent}>{agent}</li>
                  ))}
                </ul>
              </div>
            </section>
          </div>

          <Gallery />
          <Templates />
          <AgentTools />
          <InstallHelp downloads={downloads} />
        </main>

        <Dock downloads={downloads} />
        <PageScrollbar />
      </div>
    </TerminalProvider>
  );
}
