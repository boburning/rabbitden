import type {
  LibraryEntry,
  ArchiveReadError,
  RaHashStatus,
  RaIdentity,
  RaListingMatch,
  RaOwnerState,
} from '@rabbitden/contracts';
import { useQuery } from '@tanstack/react-query';
import { useRef, type ReactNode } from 'react';

import { Button } from '@/components/ui/button';
import { IndeterminateProgress } from '@/components/ui/indeterminate-progress';

import { useApplication } from '../lib/application-context';
import { errorMessage } from '../lib/errors';
import { formatDate } from '../lib/format';
import {
  GAME_BOY_SYSTEM_ID,
  capabilitiesQueryOptions,
  useRetroAchievementsCheck,
  type RetroAchievementsRequest,
} from '../lib/library-queries';
import { NesPatchPreparation } from './NesPatchPreparation';
import { RetroAchievementsProgress } from './RetroAchievementsProgress';
import { RetroAchievementsSets } from './RetroAchievementsSets';
import { RetroArchPlay } from './RetroArchPlay';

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
    case 'reader_changed':
      return 'File reader or validation rules changed. Check the file again.';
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

function archiveStatus(reason: ArchiveReadError, gameBoy: boolean) {
  const system = gameBoy ? 'Game Boy' : 'NES/Famicom';
  const extension = gameBoy ? '.gb' : '.nes';
  switch (reason.kind) {
    case 'noMatchingMember':
      return `This archive has no ${system} cartridge file. Choose a ${extension} file or an archive that contains one.`;
    case 'ambiguousMembers':
      return `This archive has more than one cartridge file. Choose an extracted ${extension} file to check.`;
    case 'encrypted':
      return 'This archive is encrypted. Choose an extracted cartridge copy.';
    case 'unsupportedCodec':
      return 'This compression method is not supported. Choose an extracted cartridge copy.';
    case 'corrupt':
      return 'The archive is damaged or incomplete. Check the original archive before trying again.';
    case 'unsupportedLayout':
      return 'This archive layout is not supported. Choose an extracted cartridge copy.';
    case 'unsafeMember':
      return 'The cartridge entry is not a safe regular file. Choose a separate cartridge copy.';
    case 'nestedArchive':
      return 'This archive contains another archive. Choose the cartridge file from the inner archive.';
    case 'resourceLimit':
      return 'This file exceeds the current read limit. Try an extracted cartridge copy, or raise the matching read budget in RADen.';
  }
}

function probeStatus(result: RaHashStatus, gameBoy: boolean) {
  switch (result.state) {
    case 'unsupported_system':
      return 'System unsupported';
    case 'archive_rejected':
      return archiveStatus(result.reason, gameBoy);
    case 'unsupported_format':
      return gameBoy
        ? 'File format not supported. Choose a Game Boy cartridge file.'
        : 'File format not supported. Choose a NES/Famicom cartridge image in iNES or NES 2.0 format.';
    case 'rejected_image':
      return gameBoy
        ? 'Couldn’t read a complete Game Boy cartridge from this file.'
        : 'Couldn’t read a complete NES/Famicom image in iNES or NES 2.0 format.';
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

export function RetroAchievementsCheck(
  request: RetroAchievementsRequest & {
    fileName: string;
    onPreparedOpened?: (entry: LibraryEntry) => void;
    renderCatalogPatch?: (suggestion: RaListingMatch | undefined, refresh: () => void) => ReactNode;
  },
) {
  const { client, data: library } = useApplication();
  const capabilities = useQuery(capabilitiesQueryOptions(client));
  const checkButton = useRef<HTMLButtonElement>(null);
  const gameBoy = request.systemId === GAME_BOY_SYSTEM_ID;
  const { saved, check, checking } = useRetroAchievementsCheck(request);
  const probeFailure =
    check.data && !check.data.identity ? probeStatus(check.data.probe.result, gameBoy) : null;
  const checkError = check.error ? errorMessage(check.error) : probeFailure;
  const staleSnapshot = saved.isError && saved.data?.ownership;
  const data = checkError || checking || staleSnapshot ? undefined : saved.data;
  const result = data?.identity;
  const game = data?.ownership?.state === 'matched' ? data.ownership.game : undefined;
  const indexStatus = ownerStatus(data?.ownership);
  const listing = result?.state === 'listed_compatible' ? result.listing : undefined;
  const patchSuggestion =
    request.available &&
    !saved.isError &&
    result?.copyId === request.copyId &&
    result.systemId === request.systemId &&
    result.observation?.fileSha256 === request.sha256
      ? listing
      : undefined;
  const status = checkError || (result ? savedStatus(result) : null);

  const details = (
    <div className="ra-file-check">
      <p>
        {gameBoy
          ? 'Check this Game Boy cartridge against saved RetroAchievements data.'
          : 'Check a NES/Famicom cartridge image in iNES or NES 2.0 format against saved RetroAchievements data.'}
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
      {client.retroArchSetup &&
        (capabilities.data?.emulatorLaunch ||
          (gameBoy
            ? capabilities.data?.retroarchGameBoyPlay
            : capabilities.data?.retroarchNesTemporaryPlay)) && (
          <RetroArchPlay
            key={`${request.copyId}:${request.sha256}`}
            clientId={request.clientId}
            service={client.retroArchSetup}
            system={gameBoy ? 'game_boy' : 'nes_famicom'}
            copyId={request.copyId}
            fileName={request.fileName}
            sourceSha256={request.sha256}
            pageGameId={request.available ? listing?.pageGameId : undefined}
            raHash={result?.observation?.raHash}
            profile={
              capabilities.data?.emulatorLaunch
                ? 'windows'
                : gameBoy
                  ? 'linux_game_boy'
                  : 'linux_nes_temporary'
            }
          />
        )}
      {result?.observation && (
        <dl className="detail-facts">
          <div>
            <dt>Saved RetroAchievements hash</dt>
            <dd className="fingerprint">{result.observation.raHash}</dd>
          </div>
        </dl>
      )}
      {game && client.retroAchievementsSets && (
        <RetroAchievementsSets
          clientId={request.clientId}
          service={client.retroAchievementsSets}
          gameId={game.gameId}
          revision={library.overview.revision}
          canRefresh={capabilities.data?.raWebApiCredentials === true}
        />
      )}
      {game && (
        <RetroAchievementsProgress
          key={game.gameId}
          clientId={request.clientId}
          service={request.service}
          gameId={game.gameId}
          canManageKey={capabilities.data?.raWebApiCredentials === true}
        />
      )}
      {!gameBoy &&
        request.available &&
        client.nesPatchPreparation &&
        capabilities.data?.patching && (
          <NesPatchPreparation
            key={`nes-patch:${request.copyId}:${request.sha256}`}
            clientId={request.clientId}
            copyId={request.copyId}
            sourceSha256={request.sha256}
            service={client.nesPatchPreparation}
            onOpened={request.onPreparedOpened}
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
  return (
    <>
      {details}
      {request.renderCatalogPatch?.(patchSuggestion, () => void saved.refetch())}
    </>
  );
}
