import assert from 'node:assert/strict';
import { test } from 'node:test';
import { menuFor, parseCommand } from './commands.ts';

test('a download command names its system however it is spaced and cased', () => {
  assert.deepEqual(parseCommand('  /Download   WINDOWS '), { kind: 'download', system: 'windows' });
  assert.deepEqual(parseCommand('/download'), { kind: 'download', system: null });
  assert.deepEqual(parseCommand('/download bsd'), { kind: 'unknown-system', name: 'bsd' });
  assert.deepEqual(parseCommand('/downloads'), { kind: 'unknown', shown: '/downloads' });
});

test('only help, theme and clear work without the slash', () => {
  assert.deepEqual(parseCommand('theme Ocean'), { kind: 'theme', theme: 'ocean' });
  assert.deepEqual(parseCommand('clear'), { kind: 'clear' });
  assert.deepEqual(parseCommand('art'), { kind: 'unknown', shown: 'art' });
});

test('the menu offers the systems once /download has a space', () => {
  const commands = (input: string) => menuFor(input, 'midnight').rows.map((row) => row.command);
  assert.deepEqual(commands('/download'), ['/download']);
  assert.deepEqual(commands('/download '), ['/download linux', '/download windows', '/download macos']);
  assert.deepEqual(commands('/download w'), ['/download windows']);
});

test('the section commands name their section, and /install takes a system', () => {
  assert.deepEqual(parseCommand(' /Gallery '), { kind: 'section', section: 'gallery' });
  assert.deepEqual(parseCommand('/templates'), { kind: 'section', section: 'templates' });
  assert.deepEqual(parseCommand('/agents'), { kind: 'section', section: 'agents' });
  assert.deepEqual(parseCommand('/install   MACOS'), { kind: 'install', system: 'macos' });
  assert.deepEqual(parseCommand('/install'), { kind: 'install', system: null });
  assert.deepEqual(parseCommand('/install bsd'), { kind: 'unknown-system', name: 'bsd' });
});
