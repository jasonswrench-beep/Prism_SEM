import assert from 'node:assert/strict';
import { test } from 'node:test';
import { byName, fromModel } from './grouping';

test('variables are grouped by their names', () => {
  assert.deepEqual(byName(['id', 'format', 'bel1', 'bel2', 'cla_1', 'cla_2', 'cla_3', 'x9']), [
    { name: 'bel', items: ['bel1', 'bel2'] },
    { name: 'cla', items: ['cla_1', 'cla_2', 'cla_3'] },
  ]);
});

test('the narrower factors of a bifactor model come first', () => {
  const load = (from: string, to: string[]) => to.map((t) => ({ from, to: t, kind: 'loading' as const }));
  const items = ['a1', 'a2', 'b1', 'b2'];
  assert.deepEqual(fromModel([...load('g', items), ...load('a', ['a1', 'a2']), ...load('b', ['b1', 'b2'])], items), [
    { name: 'a', items: ['a1', 'a2'] },
    { name: 'b', items: ['b1', 'b2'] },
  ]);
});
