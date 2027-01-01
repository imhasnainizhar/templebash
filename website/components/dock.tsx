'use client';

import { useEffect, useState, type KeyboardEvent, type MouseEvent } from 'react';
import { menuFor, suggestionFor } from '../lib/commands.ts';
import type { Downloads } from '../lib/release.ts';
import { SECTIONS } from '../lib/sections.ts';
import { PALETTES } from '../lib/themes.ts';
import { DownloadLink } from './download-link.tsx';
import { Printout } from './printout.tsx';
import { ScrollArea } from './scroll.tsx';
import { ShellPrompt } from './shell-prompt.tsx';
import { useTerminal } from './terminal.tsx';

const keepFocus = (event: MouseEvent) => event.preventDefault();

function focusIfMouse(element: HTMLElement | null) {
  if (window.matchMedia('(pointer: fine)').matches) element?.focus({ preventScroll: true });
}

// Plain anchors, so they work without script. Narrow windows show only the first.
function SectionLinks() {
  return (
    <nav className="more" aria-label="Sections">
      <span className="label">more: </span>
      {SECTIONS.map((id) => (
        <a key={id} href={`#${id}`}>
          /{id}{' '}
        </a>
      ))}
      <i aria-hidden="true">↓</i>
    </nav>
  );
}

// The bottom of the window: the answer line, the prompt with its menu, and what /download prints.
export function Dock({ downloads }: { downloads: Downloads }) {
  const terminal = useTerminal();
  const { input, selected, typing, theme, prompt, answer, printout } = terminal;
  // Where the block cursor sits, and how far the input has scrolled.
  const [view, setView] = useState({ caret: 0, scroll: 0 });

  const menu = menuFor(input, theme);
  const open = terminal.menu && menu.rows.length > 0;
  const picked = Math.min(selected, Math.max(0, menu.rows.length - 1));
  const rest = typing ? '' : suggestionFor(input, open ? menu.rows[picked] : undefined);
  const caret = Math.min(view.caret, input.length);
  const atEnd = caret >= input.length;

  function sync() {
    const element = prompt.current;
    if (!element) return;
    const next = { caret: element.selectionStart ?? element.value.length, scroll: element.scrollLeft };
    setView((now) => (now.caret === next.caret && now.scroll === next.scroll ? now : next));
  }

  // The highlighted row stays in view when the menu is too short for all of them.
  useEffect(() => {
    if (open) document.getElementById(`tb-opt-${picked}`)?.scrollIntoView({ block: 'nearest' });
  }, [open, picked]);

  // A value set by the page leaves the caret at its end.
  useEffect(sync, [input]);

  // Take focus only with a mouse or trackpad, so a phone keyboard never opens by itself.
  useEffect(() => {
    if (window.matchMedia('(pointer: fine) and (min-width: 700px)').matches) {
      prompt.current?.focus({ preventScroll: true });
    }
  }, [prompt]);

  function toggleMenu() {
    if (open) return terminal.type('', false);
    focusIfMouse(prompt.current);
    terminal.type('/', true);
  }

  function run(command: string) {
    terminal.run(command);
    focusIfMouse(prompt.current);
  }

  function onKeyDown(event: KeyboardEvent<HTMLInputElement>) {
    if (event.nativeEvent.isComposing) return;
    const atLineEnd = event.currentTarget.selectionStart === input.length;
    if (open && (event.key === 'ArrowDown' || event.key === 'ArrowUp')) {
      event.preventDefault();
      const step = event.key === 'ArrowDown' ? 1 : menu.rows.length - 1;
      return terminal.select((picked + step) % menu.rows.length);
    }
    if (event.key === 'Enter') {
      event.preventDefault();
      return terminal.run((open ? menu.rows[picked]?.command : undefined) ?? input);
    }
    if (event.key === 'Escape') {
      event.preventDefault();
      if (open) return terminal.closeMenu();
      if (printout) return terminal.closePrintout();
      return terminal.type('', false);
    }
    if (rest && !event.shiftKey && (event.key === 'Tab' || (event.key === 'ArrowRight' && atLineEnd))) {
      event.preventDefault();
      const value = input + rest;
      return terminal.type(value === '/theme' ? '/theme ' : value, true);
    }
  }

  const column = (cells: number) => ({ transform: `translateX(calc(${cells} * 1ch - ${view.scroll}px))` });

  return (
    <div className="dock">
      <Printout downloads={downloads} />

      <div className={`answer answer-${answer.kind}`}>
        {answer.kind === 'hint' && (
          <>
            <button type="button" className="hint" onMouseDown={keepFocus} onClick={() => run('/theme ocean')}>
              <span className="type">
                Type <em>/theme ocean</em> to change the colors, or click here.
              </span>
              <span className="tap">
                Tap <span className="long">to try </span>
                <em>/theme ocean</em>
              </span>
            </button>
            <SectionLinks />
          </>
        )}
        <p aria-live="polite">
          {answer.kind === 'printed' && (
            <>
              Downloads printed. <span className="type">Esc or clear removes them.</span>
              <span className="tap">Close removes them.</span>
            </>
          )}
          {answer.kind === 'text' && (
            <>
              {answer.text}{' '}
              {answer.link?.kind === 'open' && <a href={answer.link.href}>use this link</a>}
              {answer.link?.kind === 'download' && <DownloadLink>Download it</DownloadLink>}
            </>
          )}
        </p>
      </div>

      <ScrollArea axis="x" className="keys" contentClassName="keys-row" role="group" aria-label="Commands">
        <button type="button" onClick={() => terminal.run('/theme')}>
          /theme
        </button>
        <button type="button" onClick={() => terminal.run('/art')}>
          /art
        </button>
        <DownloadLink>/download</DownloadLink>
        <button type="button" aria-label="All commands" onClick={toggleMenu}>
          /
        </button>
      </ScrollArea>

      <div className="line">
        {open && (
          <div className="menu" data-title={menu.title}>
            <h2>{menu.title}</h2>
            <ScrollArea className="menu-scroll">
              <ul id="tb-menu" role="listbox" aria-label={menu.title}>
                {menu.rows.map((row, index) => (
                  <li role="presentation" key={row.command}>
                    <button
                      type="button"
                      role="option"
                      id={`tb-opt-${index}`}
                      tabIndex={-1}
                      aria-selected={index === picked}
                      onMouseDown={keepFocus}
                      onMouseMove={() => index !== selected && terminal.select(index)}
                      onClick={() => run(row.command)}
                    >
                      <b>{row.command}</b>
                      <span>{row.text}</span>
                      <i aria-hidden="true" style={row.theme && { color: PALETTES[row.theme].acc }}>
                        {row.theme && '██'}
                      </i>
                    </button>
                  </li>
                ))}
              </ul>
            </ScrollArea>
            <div className="foot">
              <span className="hints">
                <b>enter</b> run{' '}
              </span>
              <span className="hints">
                <b>tab</b> fill{' '}
              </span>
              <span className="hints">
                <b>esc</b> close
              </span>
              <button
                type="button"
                onMouseDown={keepFocus}
                onClick={() => terminal.type(input === '/' ? '' : input, false)}
              >
                <b>close</b>
              </button>
            </div>
          </div>
        )}
        <label htmlFor="tb-cmd">
          <span aria-hidden="true">
            <ShellPrompt />
          </span>
          <span className="sr">Command line for this page. Type / for commands.</span>
        </label>
        <div className={typing ? 'field typing' : 'field'}>
          <input
            id="tb-cmd"
            ref={prompt}
            type="text"
            value={input}
            maxLength={60}
            role="combobox"
            aria-expanded={open}
            aria-controls="tb-menu"
            aria-activedescendant={open ? `tb-opt-${picked}` : undefined}
            aria-autocomplete="both"
            autoComplete="off"
            autoCorrect="off"
            autoCapitalize="none"
            spellCheck={false}
            enterKeyHint="go"
            onChange={(event) => {
              // Phone keyboards report no usable key, so their typing ends the page's here.
              if (typing) return terminal.finishTyping();
              const { value } = event.target;
              terminal.type(value, value.startsWith('/'));
            }}
            onKeyDown={onKeyDown}
            onKeyUp={sync}
            onSelect={sync}
            onScroll={sync}
            onBlur={terminal.closeMenu}
          />
          <span className="over cur-at" aria-hidden="true" style={column(caret)}>
            <span className="cursor">{atEnd ? rest.slice(0, 1) : input.slice(caret, caret + 1)}</span>
          </span>
          <span className="over ghost" aria-hidden="true" style={column(atEnd ? input.length + 1 : input.length)}>
            {atEnd ? rest.slice(1) : rest}
          </span>
        </div>
        <SectionLinks />
        <button type="button" className="slash" onMouseDown={keepFocus} onClick={toggleMenu}>
          <b>/</b> commands
        </button>
      </div>

      <div className="status">
        <span>~</span>
        <button type="button" className="slash" onMouseDown={keepFocus} onClick={toggleMenu}>
          <b>/</b> commands
        </button>
      </div>
    </div>
  );
}
