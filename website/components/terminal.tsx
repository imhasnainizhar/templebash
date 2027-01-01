'use client';

// The page's terminal: what is typed, what it answered, and the theme.
import {
  createContext,
  useContext,
  useEffect,
  useRef,
  useState,
  type ReactNode,
  type RefObject,
} from 'react';
import type { AgentScreen } from '../lib/agents.ts';
import { parseCommand } from '../lib/commands.ts';
import { GUIDE_URL, SOURCE_URL } from '../lib/links.ts';
import type { PieceId } from '../lib/pieces.ts';
import { detectSystem } from '../lib/release.ts';
import type { SectionId } from '../lib/sections.ts';
import { SYSTEM_NAMES, type System } from '../lib/system.ts';
import { DEFAULT_THEME, PALETTES, THEMES, themeName, type Theme } from '../lib/themes.ts';

export type Answer =
  | { kind: 'hint' }
  | { kind: 'printed' }
  | { kind: 'text'; text: string; link?: { kind: 'open'; href: string } };

export type Printout = { id: number; only: System | null; focus: boolean };

// The art registers this once its first scene is on screen. Both answer with the scene's name.
export type ArtHandle = { next(): Promise<string>; show(piece: PieceId): Promise<string> };

type Terminal = {
  input: string;
  menu: boolean;
  selected: number;
  typing: boolean;
  theme: Theme;
  answer: Answer;
  printout: Printout | null;
  art: RefObject<ArtHandle | null>;
  prompt: RefObject<HTMLInputElement | null>;
  printoutElement: RefObject<HTMLElement | null>;
  type(value: string, menu: boolean): void;
  select(index: number): void;
  closeMenu(): void;
  // True when the command moved the focus away from the prompt.
  run(raw: string): boolean;
  say(text: string): void;
  // As `/theme` does, with its answer line.
  setTheme(theme: Theme): void;
  // Puts a piece in the opener's art and says its name in the answer line.
  showArt(piece: PieceId): void;
  // The system whose install steps to show. Null until known, and on phones.
  installSystem: System | null;
  setInstallSystem(system: System): void;
  // The open tab of the agents section.
  agentScreen: AgentScreen['id'];
  setAgentScreen(screen: AgentScreen['id']): void;
  download(system: System | null): void;
  finishTyping(): void;
  closePrintout(): void;
};

// Scrolls to a section and lands on its heading, which also closes a phone's keyboard.
function goTo(section: SectionId) {
  document.getElementById(`${section}-title`)?.focus({ preventScroll: true });
  const still = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  document.getElementById(section)?.scrollIntoView({ behavior: still ? 'auto' : 'smooth' });
}

// About the pace of a quick typist.
const KEY_MS = 45;

const TerminalContext = createContext<Terminal | null>(null);

export function useTerminal(): Terminal {
  const terminal = useContext(TerminalContext);
  if (!terminal) throw new Error('useTerminal needs a TerminalProvider');
  return terminal;
}

export function TerminalProvider({ children }: { children: ReactNode }) {
  const [input, setInput] = useState('');
  const [menu, setMenu] = useState(false);
  const [selected, setSelected] = useState(0);
  const [typing, setTyping] = useState(false);
  const [theme, paint] = useState<Theme>(DEFAULT_THEME);
  const [installSystem, setInstallSystem] = useState<System | null>(null);
  const [agentScreen, setAgentScreen] = useState<AgentScreen['id']>('plugins');
  const [answer, setAnswer] = useState<Answer>({ kind: 'hint' });
  const [printout, setPrintout] = useState<Printout | null>(null);

  const art = useRef<ArtHandle>(null);
  const prompt = useRef<HTMLInputElement>(null);
  const printoutElement = useRef<HTMLElement>(null);
  const autoType = useRef<{ stop(): void; finish(): void }>(null);
  const opener = useRef<Element>(null);
  const prints = useRef(0);

  useEffect(() => () => autoType.current?.stop(), []);

  // Only the browser knows the visitor's system. A choice already made stands.
  useEffect(() => {
    setInstallSystem((chosen) => chosen ?? detectSystem(navigator.userAgent, navigator.maxTouchPoints));
  }, []);

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
    for (const meta of document.querySelectorAll('meta[name="theme-color"]')) {
      meta.setAttribute('content', PALETTES[theme].bg);
    }
  }, [theme]);

  function type(value: string, open: boolean) {
    autoType.current?.stop();
    setInput(value);
    setMenu(open);
    setSelected(0);
  }

  const say = (text: string, link?: Extract<Answer, { kind: 'text' }>['link']) =>
    setAnswer({ kind: 'text', text, link });

  function print(only: System | null, focus: boolean) {
    opener.current = document.activeElement;
    prints.current += 1;
    setPrintout({ id: prints.current, only, focus });
    setAnswer({ kind: 'printed' });
  }

  function setTheme(next: Theme) {
    paint(next);
    say(`Theme is now ${themeName(next)}.`);
  }

  // Null asks for the next scene.
  function showArt(piece: PieceId | null) {
    if (!art.current) return say('The art has not loaded yet. Try again in a moment.');
    void (piece ? art.current.show(piece) : art.current.next()).then(
      (name) => say(`Now showing ${name}. Type /art for another.`),
      () => say('That scene did not load. Type /art to try the next.'),
    );
  }

  function run(raw: string, { focus = false } = {}): boolean {
    autoType.current?.stop();
    const command = parseCommand(raw);
    if (command.kind === 'empty') return false;
    setPrintout(null);
    // The menu and the theme list leave their own text in the prompt.
    if (command.kind !== 'menu' && command.kind !== 'theme-list') type('', false);

    switch (command.kind) {
      case 'menu':
        type('/', true);
        break;
      case 'theme-list':
        say(`${THEMES.map(themeName).join(', ')}.`);
        type('/theme ', true);
        break;
      case 'theme':
        setTheme(command.theme);
        break;
      case 'unknown-theme':
        say(`There is no theme called ${command.name.slice(0, 16)}. Type /theme to see all eight.`);
        break;
      case 'art':
        showArt(null);
        break;
      case 'section':
        say(`This is /${command.section}.`);
        goTo(command.section);
        return true;
      case 'install':
        if (command.system) setInstallSystem(command.system);
        say(command.system ? `How to install on ${SYSTEM_NAMES[command.system]}.` : 'How to install.');
        goTo('install');
        return true;
      case 'app-only':
        setAgentScreen(command.screen);
        say(`/${command.screen} works inside templebash. This is what it does.`);
        goTo('agents');
        return true;
      case 'download':
        print(command.system, focus);
        break;
      case 'unknown-system':
        say(`There is no download for ${command.name.slice(0, 16)}. Try linux, windows or macos.`);
        break;
      case 'open': {
        const href = command.target === 'guide' ? GUIDE_URL : SOURCE_URL;
        window.open(href, '_blank', 'noopener');
        const what = command.target === 'guide' ? 'the guide' : 'the source';
        say(`Opening ${what}. If nothing opened,`, { kind: 'open', href });
        break;
      }
      case 'help':
        say('Type / for all: /theme /art /download /gallery /templates /agents /install');
        break;
      case 'clear':
        setAnswer({ kind: 'hint' });
        break;
      case 'unknown':
        say(`This page cannot run "${command.shown}". Type / to see what works.`);
        break;
      default: {
        const unreachable: never = command;
        return unreachable;
      }
    }
    return false;
  }

  // A click on a Download button: the command types itself, then runs.
  function download(system: System | null) {
    if (autoType.current) return;
    const command = system ? `/download ${system}` : '/download';
    if (window.matchMedia('(prefers-reduced-motion: reduce)').matches) return run(command, { focus: true });

    setPrintout(null);
    type('', false);
    setTyping(true);
    const finish = () => run(command, { focus: true });
    // The visitor's own key press skips the rest of the typing.
    const onKey = (event: KeyboardEvent) => {
      if (event.ctrlKey || event.metaKey || event.altKey || event.key === 'Shift') return;
      if (event.key !== 'Tab') {
        event.preventDefault();
        event.stopPropagation();
      }
      finish();
    };
    let length = 0;
    const timer = window.setInterval(() => {
      length += 1;
      if (length <= command.length) setInput(command.slice(0, length));
      // A short rest, so the whole command can be read before it runs.
      else if (length > command.length + 4) finish();
    }, KEY_MS);
    window.addEventListener('keydown', onKey, true);
    autoType.current = {
      finish,
      stop() {
        window.clearInterval(timer);
        window.removeEventListener('keydown', onKey, true);
        autoType.current = null;
        setTyping(false);
      },
    };
  }

  function closePrintout() {
    const hadFocus = printoutElement.current?.contains(document.activeElement);
    setPrintout(null);
    setAnswer({ kind: 'hint' });
    if (!hadFocus) return;
    // Back to where the visitor was; never to the prompt on a phone, which would open the keyboard.
    const from = opener.current;
    if (from instanceof HTMLElement && from.isConnected && from !== document.body) {
      from.focus({ preventScroll: true });
    } else if (window.matchMedia('(pointer: fine)').matches) {
      prompt.current?.focus({ preventScroll: true });
    }
  }

  const terminal: Terminal = {
    input,
    menu,
    selected,
    typing,
    theme,
    answer,
    printout,
    art,
    prompt,
    printoutElement,
    type,
    select: setSelected,
    closeMenu: () => setMenu(false),
    run,
    say,
    setTheme,
    showArt,
    installSystem,
    setInstallSystem,
    agentScreen,
    setAgentScreen,
    download,
    finishTyping: () => autoType.current?.finish(),
    closePrintout,
  };

  return <TerminalContext.Provider value={terminal}>{children}</TerminalContext.Provider>;
}
