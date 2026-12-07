import type { LibraryEntry, RaListingMatch } from '@rabbitden/contracts';
import { useIsMutating, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { File, Info, X } from 'lucide-react';
import { useEffect, useId, useLayoutEffect, useRef, useState } from 'react';

import { Button } from '@/components/ui/button';
import { NativeSelect } from '@/components/ui/native-select';

import { useApplication } from '../lib/application-context';
import { errorMessage } from '../lib/errors';
import { displayPath, formatBytes, formatDate } from '../lib/format';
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
  capabilitiesQueryOptions,
  FAMICOM_DISK_SYSTEM_ID,
  GAME_BOY_ADVANCE_SYSTEM_ID,
  GAME_BOY_COLOR_SYSTEM_ID,
  GAME_BOY_SYSTEM_ID,
  GAME_GEAR_SYSTEM_ID,
  MASTER_SYSTEM_ID,
  type LocateCartridgeClient,
  type OpenPreparationReceiptClient,
  MEGA_DRIVE_SYSTEM_ID,
  MEGA_DUCK_SYSTEM_ID,
  MSX_SYSTEM_ID,
  NEO_GEO_CARTRIDGE_SYSTEM_ID,
  PC_ENGINE_SYSTEM_ID,
  PC_8800_SYSTEM_ID,
  NEO_GEO_POCKET_SYSTEM_ID,
  NES_FAMICOM_SYSTEM_ID,
  NINTENDO_64_SYSTEM_ID,
  NINTENDO_DS_SYSTEM_ID,
  NINTENDO_DSI_SYSTEM_ID,
  POKEMON_MINI_SYSTEM_ID,
  SEGA_32X_SYSTEM_ID,
  SG_1000_SYSTEM_ID,
  SUPER_NINTENDO_SYSTEM_ID,
  UZEBOX_SYSTEM_ID,
  VIRTUAL_BOY_SYSTEM_ID,
  WONDERSWAN_SYSTEM_ID,
  pspHomebrewCheckOptions,
  refreshCopyEvidence,
  usePreparedCopyOpening,
  type SavedSnapshot,
} from '../lib/library-queries';
import { CatalogPatchPreparation } from './CatalogPatchPreparation';
import { CopyText } from './CopyText';
import { DiscManifestDetails, UsbExtremeDetails } from './DiscManifestDetails';
import { ManualSaveSnapshots } from './ManualSaveSnapshots';
import { PpssppPlay } from './PpssppPlay';
import { PreparedCopyHistory } from './PreparedCopyHistory';
import { RetroAchievementsCheck } from './RetroAchievementsCheck';

const zipCartridgeSystems = [
  { id: NES_FAMICOM_SYSTEM_ID, name: 'NES/Famicom' },
  { id: GAME_BOY_SYSTEM_ID, name: 'Game Boy' },
  { id: GAME_BOY_COLOR_SYSTEM_ID, name: 'Game Boy Color' },
  { id: GAME_BOY_ADVANCE_SYSTEM_ID, name: 'Game Boy Advance' },
] as const;

const nintendoDsSystems = [
  { id: NINTENDO_DS_SYSTEM_ID, name: 'Nintendo DS' },
  { id: NINTENDO_DSI_SYSTEM_ID, name: 'Nintendo DSi' },
] as const;

const dskSystems = [
  { id: AMSTRAD_CPC_SYSTEM_ID, name: 'Amstrad CPC' },
  { id: APPLE_II_SYSTEM_ID, name: 'Apple II' },
] as const;

const desktopCheckSystems = [
  {
    id: MEGA_DRIVE_SYSTEM_ID,
    name: 'Mega Drive / Genesis',
    extensions: ['md', 'gen'],
    locate: true,
  },
  {
    id: NINTENDO_64_SYSTEM_ID,
    name: 'Nintendo 64',
    extensions: ['z64', 'v64', 'n64'],
    locate: true,
  },
  {
    id: SUPER_NINTENDO_SYSTEM_ID,
    name: 'Super Nintendo',
    extensions: ['sfc', 'smc'],
    locate: true,
  },
  { id: MASTER_SYSTEM_ID, name: 'Master System', extensions: ['sms'], locate: true },
  { id: GAME_GEAR_SYSTEM_ID, name: 'Game Gear', extensions: ['gg'], locate: true },
  { id: SEGA_32X_SYSTEM_ID, name: 'Sega 32X', extensions: ['32x'], locate: true },
  { id: SG_1000_SYSTEM_ID, name: 'SG-1000', extensions: ['sg'], locate: true },
  { id: FAMICOM_DISK_SYSTEM_ID, name: 'Famicom Disk System', extensions: ['fds'], locate: true },
  { id: MSX_SYSTEM_ID, name: 'MSX', extensions: ['mx1', 'mx2', 'cas'], locate: false },
  { id: ARDUBOY_SYSTEM_ID, name: 'Arduboy', extensions: ['arduboy'], locate: false },
  { id: ELEKTOR_SYSTEM_ID, name: 'Elektor TV Games Computer', extensions: ['tvc'], locate: false },
  { id: UZEBOX_SYSTEM_ID, name: 'Uzebox', extensions: ['uze'], locate: false },
  { id: APPLE_II_SYSTEM_ID, name: 'Apple II', extensions: ['po', '2mg', '2img'], locate: false },
  { id: PC_8800_SYSTEM_ID, name: 'PC-8000 / PC-8800', extensions: ['d88'], locate: true },
  { id: ATARI_2600_SYSTEM_ID, name: 'Atari 2600', extensions: ['a26'], locate: true },
  { id: ATARI_7800_SYSTEM_ID, name: 'Atari 7800', extensions: ['a78'], locate: true },
  { id: ATARI_LYNX_SYSTEM_ID, name: 'Atari Lynx', extensions: ['lnx'], locate: true },
  { id: ATARI_JAGUAR_SYSTEM_ID, name: 'Atari Jaguar', extensions: ['jag', 'j64'], locate: true },
  {
    id: NEO_GEO_POCKET_SYSTEM_ID,
    name: 'Neo Geo Pocket / Color',
    extensions: ['ngp', 'ngc', 'ngpc'],
    locate: true,
  },
  { id: WONDERSWAN_SYSTEM_ID, name: 'WonderSwan', extensions: ['ws', 'wsc'], locate: true },
  { id: VIRTUAL_BOY_SYSTEM_ID, name: 'Virtual Boy', extensions: ['vb', 'vboy'], locate: true },
  { id: POKEMON_MINI_SYSTEM_ID, name: 'Pokémon Mini', extensions: ['min'], locate: true },
  { id: NINTENDO_DS_SYSTEM_ID, name: 'Nintendo DS', extensions: ['nds'], locate: true },
  { id: NINTENDO_DSI_SYSTEM_ID, name: 'Nintendo DSi', extensions: ['dsi', 'ids'], locate: true },
  { id: COLECOVISION_SYSTEM_ID, name: 'ColecoVision', extensions: ['col', 'cv'], locate: true },
  { id: VECTREX_SYSTEM_ID, name: 'Vectrex', extensions: ['vec'], locate: true },
  { id: CHANNEL_F_SYSTEM_ID, name: 'Fairchild Channel F', extensions: ['chf'], locate: true },
  { id: SUPERVISION_SYSTEM_ID, name: 'Watara Supervision', extensions: ['sv'], locate: true },
  { id: PC_ENGINE_SYSTEM_ID, name: 'PC Engine', extensions: ['pce'], locate: true },
  { id: MEGA_DUCK_SYSTEM_ID, name: 'Mega Duck', extensions: ['duck'], locate: true },
  { id: NEO_GEO_CARTRIDGE_SYSTEM_ID, name: 'Neo Geo', extensions: ['neo'], locate: true },
] as const;

export function FileDetails({
  entry,
  sample,
  onClose,
  onRelinked,
  onPreparedOpened,
  focusDirect,
  focusOnReturn,
  saveSnapshot,
  linkedSaveRead,
}: {
  entry: LibraryEntry;
  sample: boolean;
  onClose: () => void;
  onRelinked: (fileName: string, focus: boolean) => void | Promise<void>;
  onPreparedOpened: (entry: LibraryEntry, focus: boolean) => void;
  focusDirect: boolean | undefined;
  focusOnReturn: boolean;
  saveSnapshot?: SavedSnapshot | undefined;
  linkedSaveRead?: { error: Error | null; pending: boolean; retry: () => void } | undefined;
}) {
  const { client, data } = useApplication();
  const ppsspp = client.ppssppPlay;
  const capabilities = useQuery(capabilitiesQueryOptions(client));
  const extension = entry.extension?.toLowerCase();
  const pspSourceFormat = extension === 'zip' ? 'zip' : 'pbp';
  const pspHomebrew = useQuery(
    pspHomebrewCheckOptions(client.id, entry.id, entry.sha256, pspSourceFormat),
  );
  const checkedPsp =
    extension === 'pbp' &&
    entry.availability === 'present' &&
    pspHomebrew.data?.receipt?.homebrewSha256 === entry.sha256;
  const discReview = {
    m3u: client.reviewDiscPlaylist,
    cue: client.reviewCueSheet,
    gdi: client.reviewDiscGdi,
    chd: client.reviewDiscChd,
    toc: client.reviewDiscToc,
    ccd: client.reviewDiscCcd,
    mds: client.reviewDiscMds,
    wbfs: client.reviewDiscWbfs,
    pbp: client.reviewDiscPbp,
  };
  const manifestKind =
    extension === 'm3u' ||
    extension === 'cue' ||
    extension === 'gdi' ||
    extension === 'chd' ||
    extension === 'toc' ||
    extension === 'ccd' ||
    extension === 'mds' ||
    extension === 'wbfs' ||
    extension === 'pbp'
      ? extension
      : null;
  const canUseDesktopActions =
    client.environment !== 'native' || capabilities.data?.localInventory === true;
  const review = canUseDesktopActions && manifestKind ? discReview[manifestKind] : null;
  const usbExtremeReview =
    canUseDesktopActions && entry.fileName.toLowerCase() === 'ul.cfg'
      ? client.reviewDiscUsbExtreme
      : null;
  const [playStationPbpVerified, setPlayStationPbpVerified] = useState(false);
  const [pspZipOpen, setPspZipOpen] = useState(false);
  const desktopFileCheck = desktopCheckSystems.find(({ extensions }) =>
    extensions.some((candidate) => candidate === extension),
  );
  const isDsk = extension === 'dsk';
  const desktopCheckLabel = isDsk ? 'Disk image' : desktopFileCheck?.name;
  const systemLabel = useId();
  const [archiveSystem, setArchiveSystem] = useState(
    () =>
      zipCartridgeSystems.find(({ id }) => id === saveSnapshot?.context?.systemId)?.id ??
      NES_FAMICOM_SYSTEM_ID,
  );
  const [nintendoDsSystem, setNintendoDsSystem] =
    useState<(typeof nintendoDsSystems)[number]['id']>(NINTENDO_DS_SYSTEM_ID);
  const [dskSystem, setDskSystem] = useState<(typeof dskSystems)[number]['id']>();
  const selectedSystem = isDsk
    ? dskSystem
    : extension === 'zip'
      ? archiveSystem
      : extension === 'nds'
        ? nintendoDsSystem
        : undefined;
  const systemOptions = isDsk
    ? dskSystems
    : extension === 'zip'
      ? zipCartridgeSystems
      : extension === 'nds'
        ? nintendoDsSystems
        : undefined;
  const cartridgeSystem =
    extension === 'gb'
      ? GAME_BOY_SYSTEM_ID
      : extension === 'gbc'
        ? GAME_BOY_COLOR_SYSTEM_ID
        : extension === 'gba'
          ? GAME_BOY_ADVANCE_SYSTEM_ID
          : extension === 'nes'
            ? NES_FAMICOM_SYSTEM_ID
            : undefined;
  const catalogPatch = capabilities.data?.patching ? client.catalogPatchPreparation : null;
  const checkSystem =
    selectedSystem ?? desktopFileCheck?.id ?? cartridgeSystem ?? NES_FAMICOM_SYSTEM_ID;
  const panel = useRef<HTMLElement>(null);
  const name = useRef<HTMLHeadingElement>(null);
  useLayoutEffect(() => {
    if (!focusDirect) return;
    name.current?.focus({ preventScroll: true });
    name.current?.scrollIntoView({ block: 'nearest' });
  }, [focusDirect]);
  useEffect(() => {
    if (focusOnReturn) {
      name.current?.focus({ preventScroll: true });
      name.current?.scrollIntoView({ block: 'nearest' });
    } else if (focusDirect === undefined && window.matchMedia('(max-width: 990px)').matches) {
      panel.current?.scrollIntoView({ block: 'start' });
      panel.current?.focus({ preventScroll: true });
    }
  }, [entry.id, focusOnReturn, focusDirect]);
  const openPrepared = (prepared: LibraryEntry) =>
    onPreparedOpened(prepared, panel.current?.contains(document.activeElement) ?? false);
  const renderCatalogPatch = (suggestedListing?: RaListingMatch, refreshListing?: () => void) =>
    catalogPatch &&
    (cartridgeSystem === GAME_BOY_SYSTEM_ID || cartridgeSystem === NES_FAMICOM_SYSTEM_ID) &&
    entry.availability === 'present' ? (
      <CatalogPatchPreparation
        key={`${entry.id}:${entry.sha256}`}
        clientId={client.id}
        copyId={entry.id}
        sourceSha256={entry.sha256}
        systemId={cartridgeSystem}
        service={catalogPatch}
        exportReceipt={client.exportPreparedCopyReceipt}
        suggestedListing={suggestedListing}
        refreshListing={refreshListing}
        onOpened={openPrepared}
      />
    ) : null;
  const pspPlay =
    ppsspp &&
    data.ppssppPackage &&
    entry.availability === 'present' &&
    (extension === 'zip' || (extension === 'pbp' && !playStationPbpVerified)) ? (
      <PpssppPlay
        key={`${entry.id}:${entry.sha256}:${pspSourceFormat}`}
        clientId={client.id}
        service={ppsspp}
        format={data.ppssppPackage}
        copyId={entry.id}
        fileName={entry.fileName}
        sourceSha256={entry.sha256}
        sourceFormat={pspSourceFormat}
        checkOutcome={pspHomebrew.data ?? null}
      />
    ) : null;
  return (
    <aside ref={panel} className="file-details" aria-label="Selected file details" tabIndex={-1}>
      <div className="detail-heading">
        <h2>File details</h2>
        <Button variant="ghost" type="button" onClick={onClose} aria-label="Close file details">
          <X size={18} />
        </Button>
      </div>
      <div className="detail-file-icon">
        <File size={34} strokeWidth={1.4} />
        <span>{entry.extension?.toUpperCase() || 'FILE'}</span>
      </div>
      <h3 ref={name} className="detail-name" tabIndex={-1}>
        {entry.fileName}
      </h3>
      {linkedSaveRead ? (
        <section className="detail-section">
          {linkedSaveRead.error ? (
            <p role="alert">
              File linked. Could not open its new location. {errorMessage(linkedSaveRead.error)}
            </p>
          ) : (
            <p role="status">Opening the linked file…</p>
          )}
          <Button
            type="button"
            variant="secondary"
            disabled={linkedSaveRead.pending}
            focusableWhenDisabled
            onClick={(event) => {
              if (document.activeElement === event.currentTarget)
                name.current?.focus({ preventScroll: true });
              linkedSaveRead.retry();
            }}
          >
            Retry reading file location
          </Button>
        </section>
      ) : (
        <p className={`availability ${entry.availability === 'missing' ? 'is-missing' : ''}`}>
          <span className="status-dot" />
          {entry.availability === 'missing' ? 'Missing from folder' : 'Present when last checked'}
        </p>
      )}
      {sample && <p className="sample-note">Synthetic sample · no file on your device</p>}
      {!linkedSaveRead &&
        client.locateCartridge &&
        canUseDesktopActions &&
        entry.availability === 'missing' &&
        extension &&
        (desktopFileCheck?.locate ||
          cartridgeSystem !== undefined ||
          extension === 'pbp' ||
          extension === 'zip') && (
          <LocateCartridge
            clientId={client.id}
            locate={client.locateCartridge}
            entry={entry}
            extension={extension}
            onRelinked={onRelinked}
          />
        )}
      {extension === 'zip' && pspPlay ? (
        <details
          className="detail-section"
          open={pspZipOpen}
          onToggle={(event) => setPspZipOpen(event.currentTarget.open)}
        >
          <summary>PSP homebrew in ZIP</summary>
          {pspZipOpen && pspPlay}
        </details>
      ) : (
        pspPlay
      )}
      {usbExtremeReview ? (
        <UsbExtremeDetails clientId={client.id} entry={entry} review={usbExtremeReview} />
      ) : review && manifestKind ? (
        !checkedPsp && (
          <DiscManifestDetails
            key={`${client.id}:${entry.id}:${entry.sha256}`}
            clientId={client.id}
            entry={entry}
            review={review}
            compareChdParent={client.compareDiscChdParent}
            exportPlaylist={client.exportReviewedDiscPlaylist}
            verifyPlaylistTracks={manifestKind === 'm3u' ? client.verifyDiscPlaylistTracks : null}
            kind={manifestKind}
            onPlayStationVerified={() => setPlayStationPbpVerified(true)}
          />
        )
      ) : (
        <section className="detail-section compatibility-detail">
          <div className="section-title">
            <h4>RetroAchievements</h4>
            <Info size={16} />
          </div>
          {desktopCheckLabel && !canUseDesktopActions ? (
            <p className="status-text">
              {capabilities.isPending
                ? 'Opening file check…'
                : capabilities.isError
                  ? 'Could not read file-check availability.'
                  : `${desktopCheckLabel} checks require desktop file access.`}
            </p>
          ) : client.retroAchievements ? (
            <>
              {systemOptions && (
                <div className="ra-setup-field">
                  <label htmlFor={systemLabel}>{isDsk ? 'Disk system' : 'Cartridge system'}</label>
                  <NativeSelect
                    id={systemLabel}
                    value={selectedSystem ?? ''}
                    onChange={(event) => {
                      const value = Number(event.currentTarget.value);
                      if (isDsk) {
                        const system = dskSystems.find(({ id }) => id === value);
                        if (system) setDskSystem(system.id);
                      } else if (extension === 'nds') {
                        const system = nintendoDsSystems.find(({ id }) => id === value);
                        if (system) setNintendoDsSystem(system.id);
                      } else {
                        const system = zipCartridgeSystems.find(({ id }) => id === value);
                        if (system) setArchiveSystem(system.id);
                      }
                    }}
                  >
                    {isDsk && (
                      <option value="" disabled>
                        Choose a disk system
                      </option>
                    )}
                    {systemOptions.map(({ id, name }) => (
                      <option key={id} value={id}>
                        {name}
                      </option>
                    ))}
                  </NativeSelect>
                </div>
              )}
              {(!isDsk || dskSystem !== undefined) && (
                <RetroAchievementsCheck
                  key={checkSystem}
                  clientId={client.id}
                  service={client.retroAchievements}
                  copyId={entry.id}
                  systemId={checkSystem}
                  fileName={entry.fileName}
                  sha256={entry.sha256}
                  available={entry.availability === 'present'}
                  renderCatalogPatch={renderCatalogPatch}
                  onPreparedOpened={openPrepared}
                  reviewedSave={saveSnapshot?.context ? saveSnapshot : undefined}
                />
              )}
            </>
          ) : (
            <>
              <p className="status-text">Compatibility not checked</p>
              <p>Open the desktop app to check local files.</p>
              {renderCatalogPatch()}
            </>
          )}
        </section>
      )}
      {client.preparedCopyHistory &&
        capabilities.data?.patching &&
        canUseDesktopActions &&
        entry.availability === 'present' &&
        (cartridgeSystem !== undefined || desktopFileCheck || systemOptions) && (
          <PreparedCopyHistory
            key={['preparation-history', entry.id, entry.sha256].join(':')}
            clientId={client.id}
            entry={entry}
            service={client.preparedCopyHistory}
            locate={client.locateCartridge}
            onOpened={openPrepared}
          />
        )}
      {client.openPreparedCopyReceipt &&
        capabilities.data?.patching &&
        canUseDesktopActions &&
        entry.availability === 'present' &&
        (extension === 'gb' || extension === 'nes' || extension === 'zip') && (
          <OpenPreparedReceipt
            key={['receipt', entry.id, entry.sha256].join(':')}
            clientId={client.id}
            entry={entry}
            open={client.openPreparedCopyReceipt}
            onOpened={openPrepared}
          />
        )}
      {client.manualSaves && canUseDesktopActions && (
        <ManualSaveSnapshots
          key={[entry.id, entry.sha256].join(':')}
          clientId={client.id}
          copyId={entry.id}
          copySha256={entry.sha256}
          service={client.manualSaves}
          initiallyOpen={saveSnapshot !== undefined && !saveSnapshot.context}
        />
      )}
      <section className="detail-section">
        <div className="section-title">
          <h4>Location</h4>
          <CopyText value={displayPath(entry.path)} label="file path" />
        </div>
        <p className="path-text">{displayPath(entry.path)}</p>
        <dl className="detail-facts">
          <div>
            <dt>Size</dt>
            <dd>{formatBytes(entry.sizeBytes)}</dd>
          </div>
          <div>
            <dt>Last inventoried</dt>
            <dd>{formatDate(entry.scannedAt)}</dd>
          </div>
        </dl>
      </section>
      <section className="detail-section">
        <div className="section-title">
          <h4>File fingerprint</h4>
          <CopyText value={entry.sha256} label="SHA-256 fingerprint" />
        </div>
        <code className="fingerprint">{entry.sha256}</code>
        <p className="fingerprint-explanation">
          SHA-256 identifies this file’s bytes. It is separate from a RetroAchievements game hash.
          {sample ? ' This example value is synthetic.' : ''}
        </p>
      </section>
    </aside>
  );
}

function OpenPreparedReceipt({
  clientId,
  entry,
  open,
  onOpened,
}: {
  clientId: string;
  entry: LibraryEntry;
  open: OpenPreparationReceiptClient;
  onOpened: (entry: LibraryEntry) => void;
}) {
  const action = useRef<HTMLButtonElement>(null);
  const cache = useQueryClient();
  const mutationKey = ['open-preparation-receipt', clientId, entry.id, entry.sha256];
  const busy = useIsMutating({ mutationKey }) > 0;
  const opening = usePreparedCopyOpening(
    clientId,
    mutationKey,
    () => open(entry.id, entry.sha256),
    (prepared) => {
      if (action.current?.isConnected) onOpened(prepared);
    },
  );
  const status = opening.isPending
    ? 'Opening preparation receipt…'
    : opening.data === null
      ? null
      : opening.status;
  return (
    <div className="detail-section">
      <Button
        ref={action}
        type="button"
        variant="secondary"
        disabled={busy}
        focusableWhenDisabled
        onClick={() => {
          if (!cache.isMutating({ mutationKey })) opening.mutate();
        }}
      >
        Open prepared copy from receipt
      </Button>
      {status && <p role="status">{status}</p>}
    </div>
  );
}

function LocateCartridge({
  clientId,
  locate,
  entry,
  extension,
  onRelinked,
}: {
  clientId: string;
  locate: LocateCartridgeClient;
  entry: LibraryEntry;
  extension: string;
  onRelinked: (fileName: string, focus: boolean) => void | Promise<void>;
}) {
  const helpId = useId();
  const zip = extension === 'zip';
  const medium = zip
    ? 'ZIP'
    : extension === 'fds' || extension === 'd88'
      ? 'disk image'
      : extension === 'pbp'
        ? 'file'
        : 'cartridge';
  const action = useRef<HTMLButtonElement>(null);
  const cache = useQueryClient();
  const relink = useMutation({
    mutationFn: () => locate(entry.id, entry.sha256, extension),
    networkMode: 'always',
    retry: false,
    onSuccess: async (result) => {
      if (!result) return;
      if (action.current?.isConnected) {
        await onRelinked(result.fileName, action.current === document.activeElement);
      }
      await refreshCopyEvidence(cache, clientId);
    },
  });
  return (
    <section className="detail-section" aria-label={`Locate ${medium}`}>
      <p id={helpId}>
        {zip
          ? 'Choose the original ZIP inside its Library folder.'
          : `Choose the matching .${extension} file inside its Library folder.`}
      </p>
      <Button
        ref={action}
        type="button"
        variant="secondary"
        aria-describedby={helpId}
        disabled={relink.isPending}
        focusableWhenDisabled
        onClick={() => relink.mutate()}
      >
        {zip ? 'Locate ZIP' : 'Locate file'}
      </Button>
      {relink.isPending && <p role="status">Locating the {medium}…</p>}
      {relink.isError && <p role="alert">{errorMessage(relink.error)}</p>}
    </section>
  );
}
