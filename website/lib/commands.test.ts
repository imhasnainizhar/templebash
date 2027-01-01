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
