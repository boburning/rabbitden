import type { RaHashStatus, RaIdentity, RaOwnerState } from '@rabbitden/contracts';
import { useRef } from 'react';

import { Button } from '@/components/ui/button';
import { IndeterminateProgress } from '@/components/ui/indeterminate-progress';

import { errorMessage } from '../lib/errors';
import { formatDate } from '../lib/format';
import { useRetroAchievementsCheck, type RetroAchievementsRequest } from '../lib/library-queries';
import { RetroAchievementsProgress } from './RetroAchievementsProgress';

function savedStatus(identity: RaIdentity) {
  switch (identity.state) {
    case 'listed_compatible':
      return 'Listed as compatible';
    case 'multiple_listings':
      return 'Listed on multiple pages';
    case 'unknown':
      return 'No match in imported public listings';
    case 'unobserved':
      return 'No saved file check';
    case 'copy_unavailable':
      return 'File unavailable';
    case 'copy_changed':
      return 'File changed since its saved check. Check it again.';
    case 'engine_changed':
      return 'Hashing engine changed. Check the file again.';
    case 'unsupported_system':
      return 'System unsupported';
  }
}

function ownerStatus(ownership: RaOwnerState | undefined) {
  switch (ownership?.state) {
    case 'matched':
      return `Matched ${ownership.game.title} in the saved game index.`;
    case 'multiple_games':
      return 'Multiple owning games in the saved index.';
    case 'unknown':
      return 'No match in the saved game index.';
    case 'hash_unavailable':
    case undefined:
      return null;
  }
}

function probeStatus(result: RaHashStatus) {
  switch (result.state) {
    case 'unsupported_system':
      return 'System unsupported';
    case 'unsupported_format':
      return 'File format not supported. Choose a conventional NES/Famicom cartridge image in iNES format.';
    case 'rejected_image':
      return 'Couldn’t read a complete NES/Famicom image in iNES format.';
    case 'engine_rejected':
      return 'The hashing engine rejected this image.';
    case 'copy_unavailable':
      return 'File unavailable. Check your folder connection and rescan.';
    case 'copy_changed':
      return 'File changed. Rescan its folder before checking again.';
    case 'computed':
      return 'Hash calculated. Reload the saved check to see its catalog result.';
  }
}

export function RetroAchievementsCheck(request: RetroAchievementsRequest) {
  const checkButton = useRef<HTMLButtonElement>(null);
  const { saved, check, checking } = useRetroAchievementsCheck(request);
  const probeFailure =
    check.data && !check.data.identity ? probeStatus(check.data.probe.result) : null;
  const checkError = check.error ? errorMessage(check.error) : probeFailure;
  const staleSnapshot = saved.isError && saved.data?.ownership;
  const data = checkError || checking || staleSnapshot ? undefined : saved.data;
  const result = data?.identity;
  const game = data?.ownership?.state === 'matched' ? data.ownership.game : undefined;
  const indexStatus = ownerStatus(data?.ownership);
  const listing = result?.state === 'listed_compatible' ? result.listing : undefined;
  const status = checkError || (result ? savedStatus(result) : null);

  return (
    <div className="ra-file-check">
      <p>
        Check a NES/Famicom cartridge image in iNES format against saved RetroAchievements data.
      </p>
      <div className="ra-check-actions">
        <Button
          ref={checkButton}
          type="button"
          size="sm"
          variant="secondary"
          disabled={!request.available || checking || saved.isPending}
          focusableWhenDisabled
          onClick={() => check.mutate()}
        >
          Check file
        </Button>
        {saved.isError && (
          <Button
            type="button"
            size="sm"
            variant="link"
            disabled={saved.isFetching}
            focusableWhenDisabled
            onClick={() => {
              checkButton.current?.focus();
              void saved.refetch();
            }}
          >
            Reload saved check
          </Button>
        )}
      </div>
      {(saved.isPending || checking) && (
        <div className="ra-check-progress">
          <IndeterminateProgress label={checking ? 'Checking file' : 'Opening saved check'} />
          <span>{checking ? 'Checking file…' : 'Opening saved check…'}</span>
        </div>
      )}
      <div className="ra-check-results" role="status">
        {status && (
          <div className="ra-source">
            <p className="status-text">{status}</p>
            {listing && (
              <>
                <strong>{listing.title}</strong>
                <p>Public listing page {listing.pageGameId}</p>
                <p>Captured {formatDate(listing.capturedAt)}</p>
              </>
            )}
          </div>
        )}
        {indexStatus && (
          <div className="ra-source">
            <p className="status-text">{indexStatus}</p>
            {game && (
              <>
                <p>Indexed RetroAchievements game {game.gameId}</p>
                <dl className="detail-facts">
                  <div>
                    <dt>Index source</dt>
                    <dd>
                      {game.sourceKind === 'web_api' ? 'Web API response' : 'Offline capture'}
                      {' · '}
                      <time dateTime={game.capturedAt}>{formatDate(game.capturedAt)}</time>
                    </dd>
                  </div>
                </dl>
              </>
            )}
          </div>
        )}
      </div>
      {result?.observation && (
        <dl className="detail-facts">
          <div>
            <dt>Saved RetroAchievements hash</dt>
            <dd className="fingerprint">{result.observation.raHash}</dd>
          </div>
        </dl>
      )}
      {game && (
        <RetroAchievementsProgress
          clientId={request.clientId}
          service={request.service}
          gameId={game.gameId}
        />
      )}
      {saved.isError && (
        <p role="alert">
          {result
            ? 'Couldn’t refresh the saved check. Showing the most recent result. '
            : 'Couldn’t read the saved check. '}
          {errorMessage(saved.error)}
        </p>
      )}
    </div>
  );
}
