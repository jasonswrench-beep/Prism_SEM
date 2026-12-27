import assert from 'node:assert/strict';
import { test } from 'node:test';
import { refuseDrops } from './drops';

test('files and links are refused, and variables can still be dragged', () => {
  const target = new EventTarget();
  refuseDrops(target);
  const refused = (kind: string, types: string[]) => {
    const e = Object.assign(new Event(kind, { cancelable: true }), { dataTransfer: { types, dropEffect: 'copy' } });
    target.dispatchEvent(e);
    return e.defaultPrevented;
  };
  for (const kind of ['dragover', 'drop']) {
    assert.ok(refused(kind, ['Files']));
    assert.ok(refused(kind, ['text/uri-list', 'text/plain']));
    assert.ok(!refused(kind, ['text/plain']));
  }
});
