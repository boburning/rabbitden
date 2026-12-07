import { getRouteApi, Link } from '@tanstack/react-router';
import { Search } from 'lucide-react';
import { useEffect, useRef } from 'react';

import { CopyText } from '../components/CopyText';
import { Button } from '../components/ui/button';
import { useApplication } from '../lib/application-context';
import { officialGuides } from '../lib/official-guides';

const route = getRouteApi('/guides');

export function OfficialGuidesScreen() {
  const { guide: requested, q } = route.useSearch();
  const navigate = route.useNavigate();
  const { data } = useApplication();
  const searchInput = useRef<HTMLInputElement>(null);
  const detailHeading = useRef<HTMLHeadingElement>(null);
  const priorGuide = useRef<string | undefined>(undefined);
  const guideLinks = useRef(new Map<string, HTMLAnchorElement>());
  const guide = officialGuides.find(({ id }) => id === requested);
  const query = q?.trim().toLowerCase() ?? '';
  const matches = officialGuides.filter(({ title, summary, publisher }) =>
    [title, summary, publisher].some((value) => value.toLowerCase().includes(query)),
  );

  useEffect(() => {
    if (requested) {
      detailHeading.current?.focus();
    } else if (priorGuide.current) {
      (guideLinks.current.get(priorGuide.current) ?? searchInput.current)?.focus();
    }
    priorGuide.current = requested;
  }, [requested]);

  function setQuery(next: string) {
    void navigate({ search: next ? { q: next } : {}, replace: true });
  }

  return (
    <section className="catalog-surface">
      <header className="page-heading">
        <div>
          <h1 ref={requested ? detailHeading : undefined} tabIndex={-1}>
            {requested ? (guide?.title ?? 'Guide unavailable') : 'Guides'}
          </h1>
          {!requested && <p>Find official help for RetroAchievements and emulator setup.</p>}
        </div>
      </header>
      {requested ? (
        <>
          <section className="guide-source">
            {guide ? (
              <>
                <p>{guide.summary}</p>
                <div className="guide-source-address">
                  <span>Published by {guide.publisher}</span>
                  <code>{guide.href}</code>
                  <CopyText key={guide.href} value={guide.href} label="guide address" />
                </div>
                {guide.workspace === 'emulators' ? (
                  <Link className="text-button" to="/emulators" search={{}}>
                    Open Emulator setup
                  </Link>
                ) : (
                  data.raWebApiCredentials && (
                    <Link className="text-button" to="/retroachievements">
                      Open RetroAchievements settings
                    </Link>
                  )
                )}
              </>
            ) : (
              <p>Choose another guide from the index.</p>
            )}
          </section>
          <Link className="text-button" to="/guides" search={q ? { q } : {}}>
            Return to guide search
          </Link>
        </>
      ) : (
        <>
          <search className="guide-search" aria-label="Find a guide">
            <label htmlFor="guide-search">Find a guide</label>
            <div className="guide-search-controls">
              <span className="search-field">
                <Search size={17} aria-hidden="true" />
                <input
                  ref={searchInput}
                  id="guide-search"
                  type="search"
                  value={q ?? ''}
                  onChange={(event) => setQuery(event.currentTarget.value)}
                />
              </span>
              {q && (
                <Button
                  variant="secondary"
                  type="button"
                  onClick={() => {
                    setQuery('');
                    searchInput.current?.focus();
                  }}
                >
                  Clear
                </Button>
              )}
            </div>
          </search>
          {matches.length ? (
            <ul className="guide-results">
              {matches.map(({ id, title, summary }) => (
                <li key={id}>
                  <Link
                    ref={(link) => {
                      if (!link) return;
                      guideLinks.current.set(id, link);
                      return () => {
                        guideLinks.current.delete(id);
                      };
                    }}
                    className="text-button"
                    to="/guides"
                    search={{ ...(q ? { q } : {}), guide: id }}
                  >
                    {title}
                  </Link>
                  <p>{summary}</p>
                </li>
              ))}
            </ul>
          ) : (
            <p role="status">No guides match your search.</p>
          )}
        </>
      )}
    </section>
  );
}
