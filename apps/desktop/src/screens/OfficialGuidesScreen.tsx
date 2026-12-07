import { getRouteApi, Link } from '@tanstack/react-router';
import { Search } from 'lucide-react';
import { useEffect, useRef } from 'react';

import { CopyText } from '../components/CopyText';
import { Button } from '../components/ui/button';
import { NativeSelect } from '../components/ui/native-select';
import { useApplication } from '../lib/application-context';
import {
  guideStartingPoints,
  guideTopicFromSearch,
  guideTopics,
  officialGuides,
  reviewedGuideSource,
  type GuideTopic,
} from '../lib/official-guides';

const route = getRouteApi('/guides');
const reviewDateFormat = new Intl.DateTimeFormat('en-US', {
  dateStyle: 'long',
  timeZone: 'UTC',
});

function guideSearchFilters(q?: string, topic?: GuideTopic) {
  return { ...(q ? { q } : {}), ...(topic ? { topic } : {}) };
}

export function OfficialGuidesScreen() {
  const { guide: requested, q, from, topic } = route.useSearch();
  const navigate = route.useNavigate();
  const { data } = useApplication();
  const searchInput = useRef<HTMLInputElement>(null);
  const detailHeading = useRef<HTMLHeadingElement>(null);
  const priorGuide = useRef<string | undefined>(undefined);
  const guideLinks = useRef(new Map<string, HTMLAnchorElement>());
  const guide = officialGuides.find(({ id }) => id === requested);
  const review = guide?.review && reviewedGuideSource(guide.review);
  const followUp = officialGuides.filter(({ id }) => guide?.followUp?.includes(id));
  const query = q?.trim().toLowerCase() ?? '';
  const filters = guideSearchFilters(q, topic);
  const matches = officialGuides.filter(
    ({ title, summary, publisher, topics }) =>
      (!topic || topics.includes(topic)) &&
      [title, summary, publisher].some((value) => value.toLowerCase().includes(query)),
  );

  useEffect(() => {
    if (requested) {
      detailHeading.current?.focus();
    } else if (priorGuide.current) {
      (guideLinks.current.get(priorGuide.current) ?? searchInput.current)?.focus();
    }
    priorGuide.current = requested && `${from === 'start' ? 'start' : 'result'}:${requested}`;
  }, [requested, from]);

  function rememberLink(id: string) {
    return (link: HTMLAnchorElement | null) => {
      if (!link) return;
      guideLinks.current.set(id, link);
      return () => {
        guideLinks.current.delete(id);
      };
    };
  }

  function setFilters(nextQuery?: string, nextTopic?: GuideTopic) {
    void navigate({ search: guideSearchFilters(nextQuery, nextTopic), replace: true });
  }

  return (
    <section className="catalog-surface">
      <header className="page-heading">
        <div>
          <h1 ref={requested ? detailHeading : undefined} tabIndex={-1}>
            {requested ? (guide?.title ?? 'Guide unavailable') : 'Guides'}
          </h1>
          {!requested && <p>Find official help for playing, creating, and contributing.</p>}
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
                <details key={guide.id} className="guide-source-notes">
                  <summary>Review &amp; source notes</summary>
                  {review ? (
                    <div className="guide-source-address">
                      <p>
                        Reviewed{' '}
                        <time dateTime={review.date}>
                          {reviewDateFormat.format(new Date(review.date))}
                        </time>
                        .{guide.review?.draft && ' Draft at the time of review.'}
                      </p>
                      <p>The publisher’s page may have changed since this review.</p>
                      <code>{review.address}</code>
                      <CopyText value={review.address} label="reviewed revision address" />
                    </div>
                  ) : (
                    <p>This publisher index has no recorded source revision.</p>
                  )}
                </details>
                {guide.workspace === 'emulators' && (
                  <Link className="text-button" to="/emulators" search={{}}>
                    Open Emulator setup
                  </Link>
                )}
                {guide.workspace === 'retroachievements' && data.raWebApiCredentials && (
                  <Link className="text-button" to="/retroachievements">
                    Open RetroAchievements settings
                  </Link>
                )}
              </>
            ) : (
              <p>Choose another guide from the index.</p>
            )}
          </section>
          {followUp.length > 0 && (
            <section className="guide-start" aria-labelledby="guide-follow-up">
              <h2 id="guide-follow-up">Continue with official guidance</h2>
              <ul>
                {followUp.map(({ id, title }) => (
                  <li key={id}>
                    <Link className="text-button" to="/guides" search={{ ...filters, guide: id }}>
                      {title}
                    </Link>
                  </li>
                ))}
              </ul>
            </section>
          )}
          <Link className="text-button" to="/guides" search={filters}>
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
                  onChange={(event) => setFilters(event.currentTarget.value, topic)}
                />
              </span>
              {(q || topic) && (
                <Button
                  variant="secondary"
                  type="button"
                  onClick={() => {
                    setFilters();
                    searchInput.current?.focus();
                  }}
                >
                  Clear filters
                </Button>
              )}
            </div>
            <div className="guide-topic">
              <label htmlFor="guide-topic">Topic</label>
              <NativeSelect
                id="guide-topic"
                value={topic ?? ''}
                onChange={(event) => setFilters(q, guideTopicFromSearch(event.currentTarget.value))}
              >
                <option value="">All topics</option>
                {guideTopics.map(({ id, label }) => (
                  <option key={id} value={id}>
                    {label}
                  </option>
                ))}
              </NativeSelect>
            </div>
          </search>
          {!q && !topic && (
            <section className="guide-start" aria-labelledby="guide-start-heading">
              <h2 id="guide-start-heading">Start here</h2>
              <ul>
                {guideStartingPoints.map(({ label, id }) => (
                  <li key={id}>
                    <Link
                      ref={rememberLink(`start:${id}`)}
                      className="text-button"
                      to="/guides"
                      search={{ guide: id, from: 'start' }}
                    >
                      {label}
                    </Link>
                  </li>
                ))}
              </ul>
            </section>
          )}
          {matches.length ? (
            <ul className="guide-results">
              {matches.map(({ id, title, summary }) => (
                <li key={id}>
                  <Link
                    ref={rememberLink(`result:${id}`)}
                    className="text-button"
                    to="/guides"
                    search={{ ...filters, guide: id }}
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
