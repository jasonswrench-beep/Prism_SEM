import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { test } from 'node:test';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { ORDER, plain, search, titleOf } from './index';
import { Markdown } from './markdown';

const folder = new URL('./pages/', import.meta.url);
const pages = ORDER.map((id) => {
  const text = readFileSync(new URL(`${id}.md`, folder), 'utf8');
  return { id, title: titleOf(text), text };
});
const source = (path: string) => readFileSync(new URL(path, import.meta.url), 'utf8');

test('every page is listed and has a title', () => {
  assert.deepEqual(readdirSync(folder).sort(), ORDER.map((id) => `${id}.md`).sort());
  for (const p of pages) assert.ok(p.title, p.id);
});

test('every link leads somewhere', () => {
  const examples = [...source('../../../../crates/prism-sem-app/src/teaching.rs').matchAll(/\bid: "(\w+)"/g)].map((m) => m[1]);
  assert.equal(examples.length, 5);
  for (const p of pages)
    for (const [, to] of p.text.matchAll(/\]\(([^)]+)\)/g)) {
      const [kind, id] = to.split(':');
      assert.ok(kind === 'topic' ? ORDER.includes(id) : kind === 'example' && examples.includes(id), `${p.id}: ${to}`);
    }
});

test('every place in the window that names a page names one there is', () => {
  const files = readdirSync(new URL('../components/', import.meta.url)).map((f) => source(`../components/${f}`));
  const named = [...files.join('\n').matchAll(/data-help="([\w-]+)"/g)].map((m) => m[1]);
  const sections = [...source('../components/ResultsScreen.tsx').matchAll(/help: '([\w-]+)'/g)].map((m) => m[1]);
  assert.ok(named.length >= 3 && sections.length === 11);
  for (const id of [...named, ...sections]) assert.ok(ORDER.includes(id), id);
});

test('no markup is left in what is shown', () => {
  for (const p of pages) {
    const html = renderToStaticMarkup(createElement(Markdown, { text: p.text, open: () => {} }));
    const shown = html.replace(/<(pre|code)>.*?<\/\1>/gs, '').replace(/<[^>]+>/g, '');
    assert.doesNotMatch(shown, /\*|`|\]\(|^#/m, p.id);
  }
});

test('searching finds pages by their words, the most fitting first', () => {
  assert.equal(search(pages, 'RELIABILITY')[0].page.id, 'reliability');
  assert.equal(search(pages, 'chi zebra').length, 0);
  assert.ok(search(pages, 'missing robust').some((f) => f.page.id === 'methods'));
  assert.equal(plain('# A\n\nUse **this** and `that*it`, *p* < [x](topic:y).'), 'A. Use this and that*it, p < x.');
});
