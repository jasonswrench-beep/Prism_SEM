import assert from 'node:assert/strict';
import { test } from 'node:test';
import { bare, italics, num, pText, series } from './format';

test('numbers follow APA style', () => {
  assert.equal(num(-0.004), '0.00');
  assert.equal(num(-1.5), '\u22121.50');
  assert.equal(num(null), '\u2014');
  assert.equal(bare(0.0384), '.038');
  assert.equal(bare(-0.25, 2), '\u2212.25');
  assert.equal(bare(1), '1.000');
  assert.equal(pText(0.0004), 'p < .001');
  assert.equal(pText(0.51), 'p = .510');
});

test('words', () => {
  assert.equal(series(['a', 'b']), 'a and b');
  assert.equal(series(['a', 'b', 'c']), 'a, b, and c');
  assert.deepEqual(italics('*p* = 1').map((p) => p.italic), [true, false]);
});
