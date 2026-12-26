import assert from 'node:assert/strict';
import { test } from 'node:test';
import { boundary, edgeLabel, inferKind, isAbsent, readModifier, route, setsScale, writeModifier, type DEdge, type DNode } from './diagram';

const node = (name: string, kind: DNode['kind'], x = 0, y = 0): DNode => ({ name, kind, x, y });

test('a modifier is taken apart and put together again', () => {
  for (const m of ['a', '1', '0.5*a', 'start(0.5)', 'start(0.5)*a']) assert.equal(writeModifier(readModifier(m), false), m);
  assert.equal(writeModifier(readModifier(null), false), null);
  // Freeing the loading that sets the scale has to be written; freeing any other doesn't.
  assert.equal(writeModifier(readModifier('NA'), true), 'NA');
  assert.equal(writeModifier(readModifier('NA*a'), true), 'NA*a');
  assert.equal(writeModifier({ ...readModifier('1'), value: 'free' }, false), null);
  assert.equal(writeModifier({ ...readModifier('a'), value: 'fixed' }, false), '1*a');
});

test('the first loading of each factor sets its scale', () => {
  const edges: DEdge[] = [
    { from: 'f', to: 'x1', kind: 'loading' },
    { from: 'f', to: 'x2', kind: 'loading', modifier: 'b' },
    { from: 'f', to: 'y', kind: 'regression' },
  ];
  assert.deepEqual(edges.map((e) => setsScale(e, edges, false)), [true, false, false]);
  assert.deepEqual(edges.map((e) => edgeLabel(e, edges, false)), ['1', 'b', '']);
  assert.equal(edgeLabel(edges[0], edges, true), '');
});

test('only a covariance fixed at 0 is left undrawn', () => {
  const e = (kind: DEdge['kind'], modifier?: string): DEdge => ({ from: 'a', to: 'b', kind, modifier });
  assert.deepEqual([e('covariance', '0'), e('covariance', '0.0'), e('covariance'), e('covariance', '0.5'), e('covariance', 'c(0, 0)'), e('regression', '0')].map(isAbsent), [true, true, false, false, false, false]);
});

test('an arrow means what its ends are', () => {
  assert.equal(inferKind(node('f', 'latent'), node('x', 'observed')), 'loading');
  assert.equal(inferKind(node('x', 'observed'), node('f', 'latent')), 'regression');
  assert.equal(inferKind(node('f', 'latent'), node('g', 'latent')), 'regression');
});

test('arrows end on the outlines', () => {
  assert.deepEqual(boundary(node('x', 'observed'), 100, 0), [38, 0]);
  assert.deepEqual(boundary(node('f', 'latent'), 0, 100), [0, 30]);
  const r = route(node('x', 'observed'), node('y', 'observed', 200, 0), 'regression', { x0: 0, y0: 0, x1: 200, y1: 0 });
  assert.deepEqual([r.d, r.lx], ['M38,0 L162,0', 100]);
});
