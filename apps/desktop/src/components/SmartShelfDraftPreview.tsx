import { useQuery } from '@tanstack/react-query';
import { useLayoutEffect, useRef, useState } from 'react';

import { errorMessage } from '../lib/errors';
import { applicationKeys, type SmartShelvesClient } from '../lib/library-queries';
import { LibraryPageNavigation } from './LibraryPageNavigation';
import { Button } from './ui/button';

export function SmartShelfDraftPreview({
  clientId,
  service,
  id,
  systemId,
  query,
}: {
  clientId: string;
  service: SmartShelvesClient;
  id: string;
  systemId: number | null;
  query: string | null;
}) {
  const heading = useRef<HTMLHeadingElement>(null);
  const [cursors, setCursors] = useState<readonly (number | null)[]>([null]);
  const after = cursors.at(-1) ?? null;
  const page = useQuery({
    queryKey: [...applicationKeys.smartShelves(clientId), 'preview', systemId, query, after],
    queryFn: () => service.preview(systemId, query, after),
    gcTime: 0,
    networkMode: 'always',
    retry: false,
  });
  const data = page.isSuccess && !page.isFetching ? page.data : undefined;
  const next = data?.nextAfterGameId;
  useLayoutEffect(() => {
    heading.current?.focus();
  }, []);

  function showPage(nextCursors: readonly (number | null)[]) {
    heading.current?.focus();
    setCursors(nextCursors);
  }

  return (
    <section id={id} className="smart-shelf-preview" aria-labelledby={`${id}-heading`}>
      <h4 ref={heading} id={`${id}-heading`} tabIndex={-1}>
        Draft matches
      </h4>
      {page.isFetching && <p role="status">Reading draft matches…</p>}
      {page.isError && (
        <div>
          <p role="alert">Couldn’t preview the draft. {errorMessage(page.error)}</p>
          <Button
            type="button"
            variant="secondary"
            size="sm"
            onClick={() => {
              heading.current?.focus();
              void page.refetch();
            }}
          >
            Retry preview
          </Button>
        </div>
      )}
      {data &&
        (data.games.length > 0 ? (
          <ul>
            {data.games.map((game) => (
              <li key={game.gameId}>
                {game.title} · RA {game.gameId}
              </li>
            ))}
          </ul>
        ) : (
          <p>{after ? 'No matching games on this page.' : 'No Library games match this draft.'}</p>
        ))}
      {(after || next) && (
        <LibraryPageNavigation
          label="Draft match pages"
          first={after ? () => showPage([null]) : undefined}
          prev={after ? () => showPage(cursors.slice(0, -1)) : undefined}
          next={next ? () => showPage([...cursors, next]) : undefined}
        />
      )}
    </section>
  );
}
