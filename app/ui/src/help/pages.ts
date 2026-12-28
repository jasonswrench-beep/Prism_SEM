import { keys } from '../keys';
import { ORDER, titleOf, type Page } from './index';

const files = import.meta.glob<string>('./pages/*.md', { query: '?raw', import: 'default', eager: true });

export const PAGES: Page[] = ORDER.map((id) => {
  const text = keys(files[`./pages/${id}.md`]);
  return { id, title: titleOf(text), text };
});
