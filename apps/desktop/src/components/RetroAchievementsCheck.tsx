import type {
  LibraryEntry,
  ArchiveReadError,
  RaHashStatus,
  RaListingMatch,
  RaOwnerState,
} from '@rabbitden/contracts';
import { useIsMutating, useQuery, useQueryClient } from '@tanstack/react-query';
import { Link, useRouter } from '@tanstack/react-router';
import { useCallback, useRef, type MouseEvent, type ReactNode } from 'react';

import { Button } from '@/components/ui/button';
import { IndeterminateProgress } from '@/components/ui/indeterminate-progress';

import { useApplication } from '../lib/application-context';
import { errorMessage } from '../lib/errors';
import { describeSavedRaIdentity, formatDate } from '../lib/format';
import {
  AMSTRAD_CPC_SYSTEM_ID,
  APPLE_II_SYSTEM_ID,
  ARDUBOY_SYSTEM_ID,
  ELEKTOR_SYSTEM_ID,
  ATARI_2600_SYSTEM_ID,
  ATARI_7800_SYSTEM_ID,
  ATARI_JAGUAR_SYSTEM_ID,
  COLECOVISION_SYSTEM_ID,
  VECTREX_SYSTEM_ID,
  CHANNEL_F_SYSTEM_ID,
  SUPERVISION_SYSTEM_ID,
  ATARI_LYNX_SYSTEM_ID,
  NEO_GEO_POCKET_SYSTEM_ID,
  POKEMON_MINI_SYSTEM_ID,
  PC_ENGINE_SYSTEM_ID,
  PC_8800_SYSTEM_ID,
  MEGA_DUCK_SYSTEM_ID,
  MSX_SYSTEM_ID,
  NEO_GEO_CARTRIDGE_SYSTEM_ID,
  VIRTUAL_BOY_SYSTEM_ID,
  WONDERSWAN_SYSTEM_ID,
  GAME_BOY_ADVANCE_SYSTEM_ID,
  GAME_BOY_COLOR_SYSTEM_ID,
  NES_FAMICOM_SYSTEM_ID,
  MEGA_DRIVE_SYSTEM_ID,
  MASTER_SYSTEM_ID,
  GAME_GEAR_SYSTEM_ID,
  FAMICOM_DISK_SYSTEM_ID,
  SEGA_32X_SYSTEM_ID,
  SG_1000_SYSTEM_ID,
  NINTENDO_64_SYSTEM_ID,
  NINTENDO_DS_SYSTEM_ID,
  NINTENDO_DSI_SYSTEM_ID,
  GAME_BOY_SYSTEM_ID,
  SUPER_NINTENDO_SYSTEM_ID,
  UZEBOX_SYSTEM_ID,
  capabilitiesQueryOptions,
  retroArchPlayProfile,
  retroArchRawCartridgePlayKey,
  useRetroAchievementsCheck,
  type RetroAchievementsRequest,
  type RetroArchPlayTarget,
  type SavedSnapshot,
} from '../lib/library-queries';
import { NesPatchPreparation } from './NesPatchPreparation';
import { RetroAchievementsProgress } from './RetroAchievementsProgress';
import { RetroAchievementsSets } from './RetroAchievementsSets';
import { RetroArchPlay } from './RetroArchPlay';
import { SavedMatchingListings } from './SavedMatchingListings';
import { VerifiedCartridgeCopy } from './VerifiedCartridgeCopy';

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

function archiveStatus(reason: ArchiveReadError, system: string, extension: string) {
  const arduboy = extension === 'arduboy';
  switch (reason.kind) {
    case 'noMatchingMember':
      if (arduboy) return 'The Arduboy package is missing a file listed in its manifest.';
      return extension === 'nes'
        ? 'This archive has no NES/Famicom cartridge file. Choose a .nes file or an archive that contains one.'
        : `This archive has no ${system} cartridge file. Choose an extracted .${extension} file to check.`;
    case 'ambiguousMembers':
      if (arduboy) {
        return 'The Arduboy package has duplicate names or undeclared program or flash files.';
      }
      return `This archive has more than one cartridge file. Choose an extracted .${extension} file to check.`;
    case 'encrypted':
      return arduboy
        ? 'The Arduboy package contains an encrypted file. Choose an unencrypted package.'
        : 'This archive is encrypted. Choose an extracted cartridge copy.';
    case 'unsupportedCodec':
      return arduboy
        ? 'The Arduboy package uses an unsupported compression method.'
        : 'This compression method is not supported. Choose an extracted cartridge copy.';
    case 'corrupt':
      return 'The archive is damaged or incomplete. Check the original archive before trying again.';
    case 'unsupportedLayout':
      return arduboy
        ? 'Choose a native .arduboy package with a root info.json manifest and one program.'
        : 'This archive layout is not supported. Choose an extracted cartridge copy.';
    case 'unsafeMember':
      return arduboy
        ? 'The Arduboy package contains an unsafe file entry.'
        : 'The cartridge entry is not a safe regular file. Choose a separate cartridge copy.';
    case 'nestedArchive':
      return 'This archive contains another archive. Choose the cartridge file from the inner archive.';
    case 'resourceLimit':
      return arduboy
        ? 'The Arduboy package exceeds the current read limit.'
        : 'This file exceeds the current read limit. Try an extracted cartridge copy, or raise the matching read budget in RADen.';
  }
}

function isDiskImage(extension: string) {
  return ['fds', 'd88', 'dsk', 'po', '2mg'].includes(extension);
}

function mediumName(extension: string) {
  if (isDiskImage(extension)) return 'disk image';
  if (extension === 'arduboy' || extension === 'uze') return 'package';
  if (extension === 'tvc') return 'program';
  return extension === 'cas' ? 'cassette image' : 'cartridge';
}

function probeStatus(result: RaHashStatus, system: string, extension: string) {
  const medium = mediumName(extension);
  switch (result.state) {
    case 'unsupported_system':
      return 'System unsupported';
    case 'archive_rejected':
      if (result.reason.kind === 'resourceLimit') {
        if (isDiskImage(extension)) return 'This disk image exceeds the supported disk image size.';
        if (medium === 'cassette image') return 'This cassette image exceeds the supported size.';
        if (extension === 'tvc' || extension === 'uze') {
          return `This ${system} ${medium} exceeds the current read limit.`;
        }
      }
      return archiveStatus(result.reason, system, extension);
    case 'unsupported_format':
      if (extension === 'arduboy') return 'Choose a native .arduboy package.';
      if (extension === 'tvc' || extension === 'uze') {
        return `File format not supported. Choose a raw .${extension} ${medium} for ${system}.`;
      }
      return extension !== 'nes'
        ? `File format not supported. Choose a ${medium === 'cartridge' ? 'cartridge file' : medium} for ${system}.`
        : 'File format not supported. Choose a NES/Famicom cartridge image in iNES or NES 2.0 format.';
    case 'rejected_image':
      return extension !== 'nes'
        ? `Couldn’t read a complete ${system} ${medium} from this file.`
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
    reviewedSave?: SavedSnapshot | undefined;
    onPreparedOpened?: (entry: LibraryEntry) => void;
    renderCatalogPatch?: (suggestion: RaListingMatch | undefined, refresh: () => void) => ReactNode;
  },
) {
  const { client, data: library } = useApplication();
  const router = useRouter();
  const capabilities = useQuery(capabilitiesQueryOptions(client));
  const checkButton = useRef<HTMLButtonElement>(null);
  const gameBoyCopies = capabilities.data?.verifiedGameBoyCopy;
  const sourceExtension = request.fileName.split('.').at(-1)?.toLowerCase();
  const appleSaveExtension =
    sourceExtension === 'po'
      ? 'po'
      : sourceExtension === '2mg' || sourceExtension === '2img'
        ? '2mg'
        : 'dsk';
  const appleCopy =
    appleSaveExtension === 'po'
      ? client.verifiedApple2ProDosCopy
      : appleSaveExtension === '2mg'
        ? client.verifiedApple2ContainerCopy
        : null;
  const { extension, systemName, copyService } = (
    {
      [ATARI_2600_SYSTEM_ID]: {
        extension: 'a26',
        systemName: 'Atari 2600',
        copyService: capabilities.data?.verifiedAtariCopy && client.verifiedAtari2600Copy,
      },
      [ATARI_7800_SYSTEM_ID]: {
        extension: 'a78',
        systemName: 'Atari 7800',
        copyService: capabilities.data?.verifiedAtariCopy && client.verifiedAtari7800Copy,
      },
      [ATARI_LYNX_SYSTEM_ID]: {
        extension: 'lnx',
        systemName: 'Atari Lynx',
        copyService: capabilities.data?.verifiedAtariCopy && client.verifiedAtariLynxCopy,
      },
      [ATARI_JAGUAR_SYSTEM_ID]: {
        extension: 'jag',
        systemName: 'Atari Jaguar',
        copyService: capabilities.data?.verifiedAtariCopy && client.verifiedAtariJaguarCopy,
      },
      [NEO_GEO_POCKET_SYSTEM_ID]: {
        extension: 'ngp',
        systemName: 'Neo Geo Pocket / Color',
        copyService:
          capabilities.data?.verifiedPocketAndWonderswanCopy && client.verifiedNeoGeoPocketCopy,
      },
      [WONDERSWAN_SYSTEM_ID]: {
        extension: 'ws',
        systemName: 'WonderSwan',
        copyService:
          capabilities.data?.verifiedPocketAndWonderswanCopy && client.verifiedWonderSwanCopy,
      },
      [VIRTUAL_BOY_SYSTEM_ID]: {
        extension: 'vb',
        systemName: 'Virtual Boy',
        copyService:
          capabilities.data?.verifiedVirtualBoyAndPokemonMiniCopy && client.verifiedVirtualBoyCopy,
      },
      [POKEMON_MINI_SYSTEM_ID]: {
        extension: 'min',
        systemName: 'Pokémon Mini',
        copyService:
          capabilities.data?.verifiedVirtualBoyAndPokemonMiniCopy && client.verifiedPokemonMiniCopy,
      },
      [FAMICOM_DISK_SYSTEM_ID]: {
        extension: 'fds',
        systemName: 'Famicom Disk System',
        copyService: capabilities.data?.verifiedFamicomDiskCopy && client.verifiedFamicomDiskCopy,
      },
      [MSX_SYSTEM_ID]: request.fileName.toLowerCase().endsWith('.cas')
        ? {
            extension: 'cas' as const,
            systemName: 'MSX',
            copyService:
              capabilities.data?.verifiedDedicatedCartridgeCopy && client.verifiedMsxCassetteCopy,
          }
        : { extension: 'mx1' as const, systemName: 'MSX', copyService: null },
      [AMSTRAD_CPC_SYSTEM_ID]: {
        extension: 'dsk',
        systemName: 'Amstrad CPC',
        copyService:
          capabilities.data?.verifiedDedicatedCartridgeCopy && client.verifiedAmstradCpcDiskCopy,
      },
      [APPLE_II_SYSTEM_ID]: {
        extension: appleSaveExtension,
        systemName: 'Apple II',
        copyService: capabilities.data?.verifiedDedicatedCartridgeCopy && appleCopy,
      },
      [PC_8800_SYSTEM_ID]: {
        extension: 'd88',
        systemName: 'PC-8000 / PC-8800',
        copyService:
          capabilities.data?.verifiedDedicatedCartridgeCopy && client.verifiedPc8800DiskCopy,
      },
      [SEGA_32X_SYSTEM_ID]: {
        extension: '32x',
        systemName: 'Sega 32X',
        copyService: capabilities.data?.verifiedSega32xAndSg1000Copy && client.verifiedSega32XCopy,
      },
      [SG_1000_SYSTEM_ID]: {
        extension: 'sg',
        systemName: 'SG-1000',
        copyService: capabilities.data?.verifiedSega32xAndSg1000Copy && client.verifiedSg1000Copy,
      },
      [MASTER_SYSTEM_ID]: {
        extension: 'sms',
        systemName: 'Master System',
        copyService:
          capabilities.data?.verifiedMasterSystemAndGameGearCopy && client.verifiedMasterSystemCopy,
      },
      [GAME_GEAR_SYSTEM_ID]: {
        extension: 'gg',
        systemName: 'Game Gear',
        copyService:
          capabilities.data?.verifiedMasterSystemAndGameGearCopy && client.verifiedGameGearCopy,
      },
      [MEGA_DRIVE_SYSTEM_ID]: {
        extension: 'md',
        systemName: 'Mega Drive / Genesis',
        copyService: capabilities.data?.verifiedMegaDriveCopy && client.verifiedMegaDriveCopy,
      },
      [NINTENDO_64_SYSTEM_ID]: {
        extension: 'z64',
        systemName: 'Nintendo 64',
        copyService: capabilities.data?.verifiedNintendo64Copy && client.verifiedNintendo64Copy,
      },
      [SUPER_NINTENDO_SYSTEM_ID]: {
        extension: 'sfc',
        systemName: 'Super Nintendo',
        copyService:
          capabilities.data?.verifiedSuperNintendoCopy && client.verifiedSuperNintendoCopy,
      },
      [GAME_BOY_SYSTEM_ID]: {
        extension: 'gb',
        systemName: 'Game Boy',
        copyService: gameBoyCopies && client.verifiedGameBoyCopy,
      },
      [GAME_BOY_ADVANCE_SYSTEM_ID]: {
        extension: 'gba',
        systemName: 'Game Boy Advance',
        copyService: gameBoyCopies && client.verifiedGameBoyAdvanceCopy,
      },
      [GAME_BOY_COLOR_SYSTEM_ID]: {
        extension: 'gbc',
        systemName: 'Game Boy Color',
        copyService: gameBoyCopies && client.verifiedGameBoyColorCopy,
      },
      [COLECOVISION_SYSTEM_ID]: {
        extension: 'col',
        systemName: 'ColecoVision',
        copyService:
          capabilities.data?.verifiedDedicatedCartridgeCopy && client.verifiedColecoVisionCopy,
      },
      [VECTREX_SYSTEM_ID]: {
        extension: 'vec',
        systemName: 'Vectrex',
        copyService:
          capabilities.data?.verifiedDedicatedCartridgeCopy && client.verifiedVectrexCopy,
      },
      [CHANNEL_F_SYSTEM_ID]: {
        extension: 'chf',
        systemName: 'Fairchild Channel F',
        copyService:
          capabilities.data?.verifiedDedicatedCartridgeCopy && client.verifiedChannelFCopy,
      },
      [SUPERVISION_SYSTEM_ID]: {
        extension: 'sv',
        systemName: 'Watara Supervision',
        copyService:
          capabilities.data?.verifiedDedicatedCartridgeCopy && client.verifiedSupervisionCopy,
      },
      [PC_ENGINE_SYSTEM_ID]: {
        extension: 'pce',
        systemName: 'PC Engine',
        copyService:
          capabilities.data?.verifiedDedicatedCartridgeCopy && client.verifiedPcEngineCopy,
      },
      [MEGA_DUCK_SYSTEM_ID]: {
        extension: 'duck',
        systemName: 'Mega Duck',
        copyService:
          capabilities.data?.verifiedDedicatedCartridgeCopy && client.verifiedMegaDuckCopy,
      },
      [ARDUBOY_SYSTEM_ID]: {
        extension: 'arduboy',
        systemName: 'Arduboy',
        copyService:
          capabilities.data?.verifiedDedicatedCartridgeCopy && client.verifiedArduboyPackageCopy,
      },
      [ELEKTOR_SYSTEM_ID]: {
        extension: 'tvc',
        systemName: 'Elektor TV Games Computer',
        copyService:
          capabilities.data?.verifiedDedicatedCartridgeCopy && client.verifiedElektorTvcCopy,
      },
      [UZEBOX_SYSTEM_ID]: {
        extension: 'uze',
        systemName: 'Uzebox',
        copyService: capabilities.data?.verifiedDedicatedCartridgeCopy && client.verifiedUzeboxCopy,
      },
      [NEO_GEO_CARTRIDGE_SYSTEM_ID]: {
        extension: 'neo',
        systemName: 'Neo Geo',
        copyService: capabilities.data?.verifiedDedicatedCartridgeCopy && client.verifiedNeoGeoCopy,
      },
      [NINTENDO_DS_SYSTEM_ID]: {
        extension: 'nds',
        systemName: 'Nintendo DS',
        copyService: capabilities.data?.verifiedNintendoDsCopy && client.verifiedNintendoDsCopy,
      },
      [NINTENDO_DSI_SYSTEM_ID]: {
        extension: 'dsi',
        systemName: 'Nintendo DSi',
        copyService: capabilities.data?.verifiedNintendoDsCopy && client.verifiedNintendoDsiCopy,
      },
      [NES_FAMICOM_SYSTEM_ID]: {
        extension: 'nes',
        systemName: 'NES/Famicom',
        copyService: capabilities.data?.verifiedNesCopy && client.verifiedNesCopy,
      },
    } as const
  )[request.systemId];
  const rawGameBoyColor = extension === 'gbc' && request.fileName.toLowerCase().endsWith('.gbc');
  const system = extension === 'gb' || rawGameBoyColor ? 'game_boy' : 'nes_famicom';
  const rawGameBoy = extension === 'gb' && request.fileName.toLowerCase().endsWith('.gb');
  const rawSuperNintendo =
    request.systemId === SUPER_NINTENDO_SYSTEM_ID && /\.(sfc|smc)$/i.test(request.fileName);
  const rawGameBoyAdvance =
    request.systemId === GAME_BOY_ADVANCE_SYSTEM_ID && /\.gba$/i.test(request.fileName);
  const rawCartridge = rawSuperNintendo || rawGameBoyAdvance;
  const supportedCartridge = rawGameBoy || extension === 'nes';
  const playSystem = rawGameBoyAdvance
    ? 'game_boy_advance'
    : rawSuperNintendo
      ? 'super_nintendo'
      : system;
  const playProfile =
    supportedCartridge || rawGameBoyColor || rawCartridge
      ? retroArchPlayProfile(capabilities.data, playSystem, rawGameBoyColor)
      : null;
  const queryClient = useQueryClient();
  const gbaPlay = {
    mutationKey: retroArchRawCartridgePlayKey(
      request.clientId,
      request.copyId,
      request.sha256,
      'game_boy_advance',
    ),
    exact: true,
  };
  const gbaPlayPending = useIsMutating(gbaPlay) > 0;
  const { saved, check, checking, isChecking } = useRetroAchievementsCheck(request);
  const reloadSavedCheck = saved.refetch;
  const refreshListingStatus = useCallback(() => void reloadSavedCheck(), [reloadSavedCheck]);
  const focusCheckFile = useCallback(() => checkButton.current?.focus(), []);
  const probeFailure =
    check.data && !check.data.identity
      ? probeStatus(check.data.probe.result, systemName, extension)
      : null;
  const checkError = check.error ? errorMessage(check.error) : probeFailure;
  const staleSnapshot = saved.isError && saved.data?.ownership;
  const data = checkError || checking || staleSnapshot ? undefined : saved.data;
  const result = data?.identity;
  const game = data?.ownership?.state === 'matched' ? data.ownership.game : undefined;
  const indexStatus = ownerStatus(data?.ownership);
  const listing = result?.state === 'listed_compatible' ? result.listing : undefined;
  const currentResult =
    request.available &&
    !saved.isError &&
    result?.copyId === request.copyId &&
    result.systemId === request.systemId &&
    result.observation?.fileSha256 === request.sha256;
  const confirmedListing = currentResult ? listing : undefined;
  const reviewingCheckpoint = request.reviewedSave?.context?.format === 'retroarch_state_auto';
  const verifiedUnowned = confirmedListing !== undefined && data?.ownership?.state === 'unknown';
  const requiresRawSave = ['d88', 'dsk', 'po', '2mg', 'cas', 'tvc', 'uze'].includes(extension);
  const canSaveCopy = !requiresRawSave || result?.observation?.rawInput === true;
  const status = checkError || (result ? describeSavedRaIdentity(result) : null);
  const hash = result?.observation?.raHash;
  const scopedRawPlay = rawGameBoyColor || rawCartridge;
  const gamePlayCopy: RetroArchPlayTarget | undefined =
    (supportedCartridge || (scopedRawPlay && result?.observation?.rawInput === true)) &&
    confirmedListing &&
    hash
      ? {
          copyId: request.copyId,
          sourceSha256: request.sha256,
          fileName: request.fileName,
          pageGameId: confirmedListing.pageGameId,
          raHash: hash,
          system: playSystem,
          ...(scopedRawPlay ? { listingCaptureSha256: confirmedListing.captureSha256 } : {}),
        }
      : undefined;

  function rememberOriginCopy(event?: MouseEvent<HTMLAnchorElement>) {
    const {
      href,
      pathname,
      state: { savedLibraryGameOrigin: _savedGame, ...state },
    } = router.history.location;
    if (
      pathname !== '/library' ||
      (event &&
        (event.defaultPrevented ||
          event.button !== 0 ||
          event.metaKey ||
          event.ctrlKey ||
          event.shiftKey ||
          event.altKey))
    )
      return;
    const previous = state.librarySelectedCopy;
    const preparedLocation =
      previous?.id === request.copyId && previous.sha256 === request.sha256
        ? previous.preparedLocation
        : undefined;
    router.history.replace(href, {
      ...state,
      librarySelectedCopy: {
        id: request.copyId,
        sha256: request.sha256,
        ...(request.reviewedSave ? { snapshotId: request.reviewedSave.id } : {}),
        ...(preparedLocation ? { preparedLocation } : {}),
      },
    });
    // Publish the Library entry before the link pushes its destination.
    router.history.flush();
  }

  const details = (
    <div className="ra-file-check">
      <p>
        {extension !== 'nes'
          ? `Check this ${systemName} ${mediumName(extension)} against saved RetroAchievements data.`
          : 'Check a NES/Famicom cartridge image in iNES or NES 2.0 format against saved RetroAchievements data.'}
      </p>
      <div className="ra-check-actions">
        <Button
          ref={checkButton}
          type="button"
          size="sm"
          variant="secondary"
          disabled={!request.available || checking || saved.isPending || gbaPlayPending}
          focusableWhenDisabled
          onClick={() => {
            if (!queryClient.isMutating(gbaPlay)) check.mutate();
          }}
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
      {currentResult &&
        result?.state === 'multiple_listings' &&
        hash &&
        client.readSavedMatchingListings && (
          <SavedMatchingListings
            key={`${request.clientId}:${request.copyId}:${request.sha256}:${request.systemId}:${hash}`}
            systemId={request.systemId}
            raHash={hash}
            onListingsChanged={refreshListingStatus}
            focusCheckFile={focusCheckFile}
          />
        )}
      {currentResult && !saved.isFetching && result?.state === 'unknown' && (
        <Link
          className="text-button"
          to="/guides"
          search={{ guide: 'player-compatibility-testing' }}
          onClick={rememberOriginCopy}
        >
          Read player compatibility testing guidelines
        </Link>
      )}
      {game && (
        <Link
          className="text-button"
          to="/game/$gameId"
          params={{ gameId: String(game.gameId) }}
          state={gamePlayCopy ? { gamePlayCopy } : {}}
          onClick={rememberOriginCopy}
        >
          View achievements
        </Link>
      )}
      {confirmedListing && canSaveCopy && request.onPreparedOpened && copyService && (
        <VerifiedCartridgeCopy
          key={`${request.copyId}:${request.sha256}:${confirmedListing.captureSha256}`}
          clientId={request.clientId}
          copyId={request.copyId}
          sourceSha256={request.sha256}
          listing={confirmedListing}
          extension={extension}
          fileName={request.fileName}
          service={copyService}
          exportReceipt={client.exportPreparedCopyReceipt}
          onOpened={request.onPreparedOpened}
        />
      )}
      {client.retroArchSetup && playProfile && (
        <RetroArchPlay
          key={`${request.copyId}:${request.sha256}`}
          clientId={request.clientId}
          service={client.retroArchSetup}
          system={playSystem}
          copyId={request.copyId}
          fileName={request.fileName}
          sourceSha256={request.sha256}
          onViewSession={rememberOriginCopy}
          pageGameId={
            rawGameBoyColor || rawCartridge
              ? confirmedListing?.pageGameId
              : request.available
                ? listing?.pageGameId
                : undefined
          }
          listingCaptureSha256={
            rawGameBoyColor || (rawCartridge && result?.observation?.rawInput === true)
              ? confirmedListing?.captureSha256
              : undefined
          }
          isFileCheckPending={rawCartridge ? isChecking : undefined}
          expectedOwnerGameId={
            game?.gameId ?? (reviewingCheckpoint && verifiedUnowned ? null : undefined)
          }
          verifiedUnowned={verifiedUnowned}
          allowStart={
            !reviewingCheckpoint ||
            (confirmedListing !== undefined && (game !== undefined || verifiedUnowned))
          }
          gameBoyColorRaw={rawGameBoyColor && result?.observation?.rawInput === true}
          raHash={result?.observation?.raHash}
          profile={playProfile}
          saveReview={
            request.reviewedSave
              ? { snapshot: request.reviewedSave, checkedSystemId: request.systemId }
              : undefined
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
      {extension === 'nes' &&
        request.available &&
        client.nesPatchPreparation &&
        capabilities.data?.patching && (
          <NesPatchPreparation
            key={`nes-patch:${request.copyId}:${request.sha256}`}
            clientId={request.clientId}
            copyId={request.copyId}
            sourceSha256={request.sha256}
            service={client.nesPatchPreparation}
            exportReceipt={client.exportPreparedCopyReceipt}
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
      {request.renderCatalogPatch?.(confirmedListing, () => void saved.refetch())}
    </>
  );
}
