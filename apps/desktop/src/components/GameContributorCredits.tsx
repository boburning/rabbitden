import { useIsMutating, useMutation, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';

import { Button } from '@/components/ui/button';

import { errorMessage } from '../lib/errors';
import type { GameContributorCreditsClient } from '../lib/library-queries';
import { CopyText } from './CopyText';
import { LibraryPageNavigation } from './LibraryPageNavigation';

type Capture = NonNullable<Awaited<ReturnType<GameContributorCreditsClient>>>;
type CreditRole = Capture['credits'][number]['role'];

const roles: Record<CreditRole, string> = {
  achievement_author: 'Achievement author',
  achievement_maintainer: 'Achievement maintainer',
  achievement_artwork: 'Achievement artwork',
  achievement_design: 'Achievement design',
  achievement_set_artwork: 'Achievement set artwork',
  achievement_set_banner: 'Achievement set banner',
  achievement_logic: 'Achievement logic',
  achievement_set_playtesting: 'Achievement set playtesting',
  achievement_writing: 'Achievement writing',
  hash_compatibility_testing: 'Hash compatibility testing',
};

const PAGE_SIZE = 24;

export function GameContributorCredits({
  clientId,
  gameId,
  readCredits,
}: {
  clientId: string;
  gameId: number;
  readCredits: GameContributorCreditsClient;
}) {
  const [capture, setCapture] = useState<Capture | null>(null);
  const [offset, setOffset] = useState(0);
  const cache = useQueryClient();
  const mutationKey = ['read-game-credits', clientId, gameId] as const;
  const pending = useIsMutating({ mutationKey, exact: true }) > 0;
  const read = useMutation({
    mutationKey,
    mutationFn: () => readCredits(gameId),
    networkMode: 'always',
    retry: false,
    gcTime: 0,
    onSuccess: (result) => {
      if (result) {
        setCapture(result);
        setOffset(0);
      }
    },
  });

  return (
    <details className="ra-game-index-details ra-contributor-credits">
      <summary>Contributor credits</summary>
      <Button
        type="button"
        size="sm"
        variant="secondary"
        disabled={pending}
        focusableWhenDisabled
        onClick={() => {
          if (!cache.isMutating({ mutationKey, exact: true })) read.mutate();
        }}
      >
        {pending ? 'Opening saved page…' : 'Choose saved game page'}
      </Button>
      {read.isError && (
        <p role="alert">Couldn’t read contributor credits. {errorMessage(read.error)}</p>
      )}
      {capture && (
        <>
          <p className="ra-official-game-destination">
            Credits source <code>{capture.sourceUrl}</code>{' '}
            <CopyText
              key={capture.sourceUrl}
              value={capture.sourceUrl}
              label="credits source link"
            />
          </p>
          {capture.credits.length === 0 ? (
            <p role="status">Contributor credits are unavailable in this saved page.</p>
          ) : (
            <>
              <ul>
                {capture.credits.slice(offset, offset + PAGE_SIZE).map((credit, index) => (
                  <li key={index}>
                    <bdi>{credit.displayName}</bdi> · {roles[credit.role]}
                  </li>
                ))}
              </ul>
              {capture.credits.length > PAGE_SIZE && (
                <>
                  <p role="status">
                    {offset + 1}–{Math.min(offset + PAGE_SIZE, capture.credits.length)} of{' '}
                    {capture.credits.length} captured credits
                  </p>
                  <LibraryPageNavigation
                    label="Contributor credit pages"
                    first={offset > 0 ? () => setOffset(0) : undefined}
                    prev={offset > 0 ? () => setOffset(offset - PAGE_SIZE) : undefined}
                    next={
                      offset + PAGE_SIZE < capture.credits.length
                        ? () => setOffset(offset + PAGE_SIZE)
                        : undefined
                    }
                  />
                </>
              )}
            </>
          )}
        </>
      )}
    </details>
  );
}
