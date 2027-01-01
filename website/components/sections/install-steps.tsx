// The steps for each system, in the words and facts of docs/install.md.
import type { ReactNode } from 'react';
import { BUILD_URL, CHECK_URL, installFile, LIMITS_URL, type FileKind } from '../../lib/install.ts';
import { RELEASES_URL, SOURCE_URL } from '../../lib/links.ts';
import { formatSize, type Downloads } from '../../lib/release.ts';
import { SYSTEM_NAMES, type System } from '../../lib/system.ts';
import { DownloadLink } from '../download-link.tsx';
import { Command } from './install-command.tsx';
import styles from './install-steps.module.css';

const GIT_URL = 'https://git-scm.com/download/win';
const RUSTUP_URL = 'https://rustup.rs';

// What was tried by hand, per system (docs/known-limits.md).
const beta = <span className={styles.whole}>1.0.0-beta.3</span>;
const TRIED: Record<System, ReactNode> = {
  linux: <>Automatic tests run on Linux. It was last tried by hand with {beta}.</>,
  windows: 'Windows has not been tried by hand yet. Only the automatic tests run there.',
  macos: <>Automatic tests run on macOS. It was last tried by hand with {beta}.</>,
};

function Box({ title, children }: { title: string; children: ReactNode }) {
  return (
    <div className={styles.box}>
      <h4 className={styles.title}>{title}</h4>
      {children}
    </div>
  );
}

function FileLine({ downloads, kind }: { downloads: Downloads; kind: FileKind }) {
  const file = installFile(downloads, kind);
  return (
    <p className={styles.file}>
      <a href={file.url}>{file.name}</a>
      <span>{file.size === null ? 'release page' : formatSize(file.size)}</span>
    </p>
  );
}

function Check({ downloads, children }: { downloads: Downloads; children: ReactNode }) {
  return (
    <Box title="Check your download">
      <p>
        Put <a href={downloads.sums?.url ?? RELEASES_URL}>SHA256SUMS.txt</a> from the release in the same folder as your
        download.
      </p>
      {children}
      <p>
        <a href={CHECK_URL}>More about checking</a>
      </p>
    </Box>
  );
}

function Build({ system, children }: { system: System; children: ReactNode }) {
  const windows = system === 'windows';
  return (
    <Box title="Build from source">
      <p>{children}</p>
      <Command
        what={`the build commands for ${SYSTEM_NAMES[system]}`}
        prompt={windows ? '>' : '$'}
        lines={[
          `git clone ${SOURCE_URL}.git`,
          'cd templebash',
          'rustup toolchain install',
          'cargo build --release --locked -p tb-app',
          windows ? 'target\\release\\templebash.exe' : './target/release/templebash',
        ]}
      />
      <p>
        <a href={BUILD_URL}>More about building</a>
      </p>
    </Box>
  );
}

const rustup = (
  <a href={RUSTUP_URL} target="_blank" rel="noopener">
    Rust through rustup
  </a>
);

function Linux({ downloads }: { downloads: Downloads }) {
  const deb = installFile(downloads, 'deb').name;
  const tar = installFile(downloads, 'tar').name;
  const appimage = installFile(downloads, 'appimage').name;
  return (
    <>
      <div>
        <Box title="Debian and Ubuntu">
          <FileLine downloads={downloads} kind="deb" />
          <Command what="the command for the .deb" lines={[`sudo apt install ./${deb}`]} />
        </Box>
        <Box title="Other Linux, x86_64">
          <FileLine downloads={downloads} kind="tar" />
          <Command
            what="the commands for the .tar.gz"
            lines={[`tar -xzf ${tar}`, `cd ${tar.replace(/\.tar\.gz$/, '')}`, './install.sh']}
          />
          <p>
            This installs for your user only, under <code>~/.local</code>, and adds templebash to your app menu. To try it
            without installing, run <code>./templebash</code> in that folder. To remove it, run{' '}
            <code className={styles.whole}>./install.sh --uninstall</code>.
          </p>
        </Box>
        <Box title="Without installing">
          <FileLine downloads={downloads} kind="appimage" />
          <Command what="the commands for the AppImage" lines={[`chmod +x ${appimage}`, `./${appimage}`]} />
          <p>
            The AppImage uses FUSE. If it reports that it cannot mount, install your system&rsquo;s FUSE package, or add{' '}
            <code className={styles.whole}>--appimage-extract-and-run</code> to the second command. To remove it, delete the file.
          </p>
        </Box>
      </div>
      <div>
        <Box title="Before you start">
          <p>You need X11 or Wayland. The release notes name the oldest glibc version the files run on.</p>
        </Box>
        <Check downloads={downloads}>
          <Command what="the checksum command for Linux" lines={['sha256sum -c SHA256SUMS.txt --ignore-missing']} />
        </Check>
        <Build system="linux">
          You need {rustup} and Git. On Debian and Ubuntu, <code>sudo apt install build-essential git</code> gives you the
          compiler tools.
        </Build>
      </div>
    </>
  );
}

function Windows({ downloads }: { downloads: Downloads }) {
  const setup = installFile(downloads, 'setup').name;
  return (
    <>
      <div>
        <Box title="Windows 10 22H2 or later">
          <FileLine downloads={downloads} kind="setup" />
          <ol className={styles.steps}>
            <li>
              For Linux commands, install{' '}
              <a href={GIT_URL} target="_blank" rel="noopener">
                Git for Windows
              </a>{' '}
              first.
            </li>
            <li>
              Run <code>{setup}</code>.
            </li>
            <li className={styles.warning}>
              <strong>Windows warns you the first time</strong>
              When Windows says <b>Windows protected your PC</b>, choose <b>More info</b>, then <b>Run anyway</b>. The
              files are not signed by a paid certificate, so Windows cannot tell who made them.
            </li>
            <li>Open templebash from the Start menu.</li>
          </ol>
          <p>
            The setup program installs for your user only and needs no administrator. It can also add templebash to your
            PATH. To remove it, open <b>Settings</b>, <b>Apps</b>, <b>Installed apps</b>.
          </p>
        </Box>
        <Box title="Without installing">
          <FileLine downloads={downloads} kind="zip" />
          <p>
            Extract the whole <code>.zip</code> and double-click <code>templebash.exe</code>. Windows shows the same
            warning.
          </p>
        </Box>
      </div>
      <div>
        <Check downloads={downloads}>
          <p>In PowerShell, compare the output with the line for your file.</p>
          <Command
            what="the checksum command for Windows"
            prompt=">"
            lines={[`Get-FileHash .\\${setup} -Algorithm SHA256`]}
          />
        </Check>
        <Build system="windows">
          You need {rustup} and Git. Install the Visual Studio C++ build tools when rustup asks for them.
        </Build>
      </div>
    </>
  );
}

function Mac({ downloads }: { downloads: Downloads }) {
  return (
    <>
      <div>
        <Box title="macOS 13 or later">
          <p>One file for Apple silicon and Intel.</p>
          <FileLine downloads={downloads} kind="dmg" />
          <ol className={styles.steps}>
            <li>
              Open the <code>.dmg</code> and drag <code>templebash.app</code> onto <b>Applications</b>.
            </li>
            <li className={styles.warning}>
              <strong>macOS blocks it the first time</strong>
              Open templebash once. macOS blocks it. Close the warning. The files are not signed by a paid certificate, so
              macOS cannot tell who made them.
            </li>
            <li>
              Open <b>System Settings</b>, then <b>Privacy &amp; Security</b>. Scroll to <b>Security</b> and click{' '}
              <b>Open Anyway</b>. The button stays for about an hour after step 2.
            </li>
            <li>Confirm with your password.</li>
          </ol>
          <p>To remove it, move the app to the Trash.</p>
        </Box>
        <Box title="Plain zip">
          <FileLine downloads={downloads} kind="maczip" />
          <p>
            Unzip it and move the app to <b>Applications</b>. The steps after that are the same.
          </p>
        </Box>
      </div>
      <div>
        <Check downloads={downloads}>
          <Command what="the checksum command for macOS" lines={['shasum -a 256 -c SHA256SUMS.txt --ignore-missing']} />
        </Check>
        <Build system="macos">
          You need {rustup} and Git. Install the Xcode command line tools with <code className={styles.whole}>xcode-select --install</code>.
        </Build>
      </div>
    </>
  );
}

const STEPS: Record<System, (props: { downloads: Downloads }) => ReactNode> = {
  linux: Linux,
  windows: Windows,
  macos: Mac,
};

export function InstallSteps({ system, downloads }: { system: System; downloads: Downloads }) {
  const Steps = STEPS[system];
  return (
    <>
      <div className={styles.head}>
        <DownloadLink system={system} className={styles.download}>
          Download for {SYSTEM_NAMES[system]}
        </DownloadLink>
        <p>
          {TRIED[system]} <a href={LIMITS_URL}>Known limits</a>
        </p>
      </div>
      <div className={styles.columns}>
        <Steps downloads={downloads} />
      </div>
    </>
  );
}
