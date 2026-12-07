import type { RaPublicCatalogBrowsePage, RaPublicCatalogRequest } from '@rabbitden/contracts';
import { useMutation } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import type { MouseEvent } from 'react';

import { Button } from './ui/button';

type DrawRequest = Pick<RaPublicCatalogRequest, 'systemId' | 'query' | 'achievements'>;

export function DiscoverCatalogDraw({
  result,
  request,
  drawGame,
  canRead,
  onRefresh,
  onOpen,
}: {
  result: RaPublicCatalogBrowsePage;
  request: RaPublicCatalogRequest;
  drawGame: (request: DrawRequest) => Promise<RaPublicCatalogBrowsePage | null>;
  canRead: boolean;
  onRefresh: () => void;
  onOpen: (event: MouseEvent<HTMLAnchorElement>, gameId: number) => void;
}) {
  const draw = useMutation({
    mutationFn: () =>
      drawGame({
        systemId: request.systemId,
        query: request.query,
        achievements: request.achievements,
      }),
    networkMode: 'always',
    retry: false,
  });
  const drawn = draw.data;
  const stale =
    draw.isSuccess &&
    (drawn?.catalog.captureSha256 !== result.catalog.captureSha256 ||
      drawn.catalog.capturedAt !== result.catalog.capturedAt);
  const game = !stale && canRead ? drawn?.games[0] : undefined;
  const empty = result.matchingGames === 0;

  return (
    <div className="catalog-draw">
      <Button
        type="button"
        variant="secondary"
        disabled={empty || !canRead || draw.isPending || stale}
        focusableWhenDisabled={!empty && canRead && (draw.isPending || stale)}
        onClick={() => draw.mutate()}
      >
        Random
      </Button>
      {stale && (
        <Button
          type="button"
          variant="secondary"
          onClick={() => {
            draw.reset();
            onRefresh();
          }}
        >
          Reload catalog
        </Button>
      )}
      <div role="status">
        {empty && 'Random needs at least one matching game.'}
        {draw.isPending && 'Drawing from all matching saved games…'}
        {draw.isError && 'Couldn’t draw a game. Try Random again.'}
        {stale && 'The saved catalog changed. Reload it before drawing again.'}
        {game && (
          <>
            Random pick{' '}
            <Link
              className="text-button"
              to="/game/$gameId"
              params={{ gameId: String(game.gameId) }}
              onClick={(event) => onOpen(event, game.gameId)}
            >
              {game.title}
            </Link>
          </>
        )}
      </div>
    </div>
  );
}
