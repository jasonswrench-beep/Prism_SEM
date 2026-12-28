import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { keys } from './keys';

test('shortcuts are written as a Mac writes them, on a Mac only', () => {
  assert.equal(keys('Ctrl+Shift+S, Ctrl+1, Ctrl+Enter, Ctrl+Z, Ctrl+Y, F1', true), '⇧⌘S, ⌘1, ⌘Return, ⌘Z, ⇧⌘Z, ⌘?');
  assert.equal(keys('Ctrl+Shift+S, F1', false), 'Ctrl+Shift+S, F1');
  const page = readFileSync(new URL('./help/pages/keyboard.md', import.meta.url), 'utf8');
  assert.doesNotMatch(keys(page, true), /Ctrl|F1/);
});
