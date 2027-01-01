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
import { parseCommand } from '../lib/commands.ts';
import { GUIDE_URL, SOURCE_URL } from '../lib/links.ts';
import type { System } from '../lib/system.ts';
import { DEFAULT_THEME, PALETTES, THEMES, themeName, type Theme } from '../lib/themes.ts';

export type Answer =
  | { kind: 'hint' }
  | { kind: 'printed' }
  | { kind: 'text'; text: string; link?: { kind: 'open'; href: string } | { kind: 'download' } };

export type Printout = { id: number; only: System | null; focus: boolean };

// The art registers this once its first scene is on screen.
export type ArtHandle = { next(): Promise<string> };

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
  run(raw: string): void;
  say(text: string): void;
  download(system: System | null): void;
  finishTyping(): void;
  closePrintout(): void;
};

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
  const [theme, setTheme] = useState<Theme>(DEFAULT_THEME);
  const [answer, setAnswer] = useState<Answer>({ kind: 'hint' });
  const [printout, setPrintout] = useState<Printout | null>(null);

  const art = useRef<ArtHandle>(null);
  const prompt = useRef<HTMLInputElement>(null);
  const printoutElement = useRef<HTMLElement>(null);
  const autoType = useRef<{ stop(): void; finish(): void }>(null);
  const opener = useRef<Element>(null);
  const prints = useRef(0);

  useEffect(() => () => autoType.current?.stop(), []);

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

  function run(raw: string, { focus = false } = {}) {
    autoType.current?.stop();
    const command = parseCommand(raw);
    if (command.kind === 'empty') return;
    setPrintout(null);
    if (command.kind === 'menu') return type('/', true);
    if (command.kind === 'theme-list') {
      say(`${THEMES.map(themeName).join(', ')}.`);
      return type('/theme ', true);
    }
    type('', false);

    switch (command.kind) {
      case 'theme':
        setTheme(command.theme);
        return say(`Theme is now ${themeName(command.theme)}.`);
      case 'unknown-theme':
        return say(`There is no theme called ${command.name.slice(0, 16)}. Type /theme to see all eight.`);
      case 'art':
        if (!art.current) return say('The art has not loaded yet. Try again in a moment.');
        return void art.current.next().then(
          (name) => say(`Now showing ${name}. Type /art for another.`),
          () => say('That scene did not load. Type /art to try the next.'),
        );
      case 'download':
        return print(command.system, focus);
      case 'unknown-system':
        return say(`There is no download for ${command.name.slice(0, 16)}. Try linux, windows or macos.`);
      case 'open': {
        const href = command.target === 'guide' ? GUIDE_URL : SOURCE_URL;
        window.open(href, '_blank', 'noopener');
        const what = command.target === 'guide' ? 'the guide' : 'the source';
        return say(`Opening ${what}. If nothing opened,`, { kind: 'open', href });
      }
      case 'help':
        return say('/theme, /art, /download, /guide, /source, clear. Type / for the menu.');
      case 'clear':
        return setAnswer({ kind: 'hint' });
      case 'app-only':
        return say(`${command.command} works inside templebash, not on this page.`, { kind: 'download' });
      case 'unknown':
        return say(`This page cannot run "${command.shown}". Type / to see what works.`);
      default: {
        const unreachable: never = command;
        return unreachable;
      }
    }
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
    download,
    finishTyping: () => autoType.current?.finish(),
    closePrintout,
  };

  return <TerminalContext.Provider value={terminal}>{children}</TerminalContext.Provider>;
}
