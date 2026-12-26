import { useEffect, useRef, useState } from 'react';
import { Icon } from '../components/Icon';
import { GROUPS, search } from './index';
import { Markdown } from './markdown';
import { PAGES } from './pages';

/** The pages visited, the one shown last. 'contents' is the list of them all. */
export type Trail = string[];

/** Help beside the work, so its steps can be followed while they are read. */
export function HelpPanel({ trail, onTrail, onExample, onClose }: { trail: Trail; onTrail: (t: Trail) => void; onExample: (id: string) => void; onClose: () => void }) {
  const [query, setQuery] = useState('');
  const heading = useRef<HTMLHeadingElement>(null);
  const scroller = useRef<HTMLDivElement>(null);
  const id = trail[trail.length - 1];
  const at = PAGES.findIndex((p) => p.id === id);
  const page = PAGES[at];
  const found = query.trim() ? search(PAGES, query) : null;
  // A new page starts at its top, and a screen reader begins with its title.
  useEffect(() => {
    scroller.current?.scrollTo(0, 0);
    heading.current?.focus();
  }, [trail]);
  const open = (to: string) => {
    if (to.startsWith('example:')) return onExample(to.slice(8));
    setQuery('');
    onTrail(to === id ? [...trail] : [...trail, to]);
  };
  const link = (to: string, label: string) => (
    <button type="button" className="helplink" onClick={() => open(to)}>
      {label}
    </button>
  );
  return (
    <aside className="help" aria-label="Help" onKeyDown={(e) => e.key === 'Escape' && (e.stopPropagation(), query ? setQuery('') : onClose())}>
      <div className="helpbar">
        <button type="button" className="btn" disabled={trail.length < 2} onClick={() => (setQuery(''), onTrail(trail.slice(0, -1)))}>
          Back
        </button>
        <button type="button" className="btn" onClick={() => open('contents')}>
          All pages
        </button>
        <input className="input" type="search" placeholder="Search help" aria-label="Search help" value={query} onChange={(e) => setQuery(e.target.value)} />
        <button type="button" className="iconbtn" aria-label="Close help" title="Escape" onClick={onClose}>
          <Icon name="close" />
        </button>
      </div>
      <div className="helptext" ref={scroller}>
        {found ? (
          <>
            <h2 aria-live="polite">{found.length ? (found.length === 1 ? '1 page' : `${found.length} pages`) : 'Nothing found'}</h2>
            {!found.length && <p>No page has all of these words. Try fewer, or look through all pages.</p>}
            <ul className="found">
              {found.map((f) => (
                <li key={f.page.id}>
                  {link(f.page.id, f.page.title)}
                  <p className="muted small">{f.around}</p>
                </li>
              ))}
            </ul>
          </>
        ) : page ? (
          <>
            <h2 ref={heading} tabIndex={-1}>
              {page.title}
            </h2>
            <Markdown text={page.text} open={open} />
            {PAGES[at + 1] && <p className="next">Next page: {link(PAGES[at + 1].id, PAGES[at + 1].title)}</p>}
          </>
        ) : (
          <>
            <h2 ref={heading} tabIndex={-1}>
              All pages
            </h2>
            {GROUPS.map((g) => (
              <section key={g.title}>
                <h3>{g.title}</h3>
                <ul className="found">
                  {g.pages.map((p) => (
                    <li key={p}>{link(p, PAGES.find((x) => x.id === p)!.title)}</li>
                  ))}
                </ul>
              </section>
            ))}
          </>
        )}
      </div>
    </aside>
  );
}
