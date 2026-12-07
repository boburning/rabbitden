import type { LibraryEntry, RaListingMatch } from '@rabbitden/contracts';
import {
  skipToken,
  useIsMutating,
  useMutation,
  useQuery,
  useQueryClient,
} from '@tanstack/react-query';
import { useRef } from 'react';

import { Button } from '@/components/ui/button';

import { errorMessage } from '../lib/errors';
import { displayPath } from '../lib/format';
import {
  type ExportPreparedCopyReceiptClient,
  type VerifiedCartridgeCopyClient,
  refreshPreparedCopyHistory,
  usePreparedCopyOpening,
  usePreparedCopyReceiptExport,
} from '../lib/library-queries';

type SaveResult = NonNullable<Awaited<ReturnType<VerifiedCartridgeCopyClient['save']>>>;
type SaveOutcome = { result: SaveResult | null | undefined; error: Error | null };

function mediumName(extension: string) {
  if (extension === 'cas') return 'cassette image';
  if (extension === 'tvc') return 'Elektor TVC program';
  if (extension === 'uze') return 'Uzebox package';
  if (extension === 'arduboy') return 'Arduboy package';
  return ['fds', 'd88', 'dsk', 'po', '2mg'].includes(extension) ? 'disk image' : 'cartridge copy';
}

function saveStatus(result: SaveResult, extension: string, system: string) {
  const medium = mediumName(extension);
  switch (result.state) {
    case 'prepared':
      return result.copy.directorySyncError
        ? 'The copy was written, but the app could not finish syncing the destination folder.'
        : `Saved a verified ${medium}.`;
    case 'copy_rejected':
      if (result.reason.state === 'copy_changed')
        return 'The source file changed. Rescan its folder and check the file again.';
      if (result.reason.state === 'copy_unavailable')
        return 'The source file is unavailable. Check its folder and scan again.';
      if (extension === 'tvc' || extension === 'uze') {
        return result.reason.state === 'unsupported_format'
          ? `Choose a raw .${extension} file.`
          : `Could not read a supported ${medium} from this file.`;
      }
      if (extension === 'arduboy') {
        return result.reason.state === 'unsupported_format'
          ? 'Choose a native .arduboy package.'
          : 'Could not read a supported Arduboy package from this file.';
      }
      if (medium === 'cassette image') {
        return result.reason.state === 'unsupported_format'
          ? 'Choose a raw MSX cassette in .cas format.'
          : 'Could not read a supported MSX cassette from this file.';
      }
      if (medium === 'disk image') {
        if (result.reason.state === 'unsupported_format')
          return extension === '2mg'
            ? 'Choose a valid Apple II 2IMG disk image.'
            : `Choose a raw ${system} image in .${extension} format.`;
        return `Could not read a supported ${system} disk image from this file.`;
      }
      if (result.reason.state === 'unsupported_format' && extension === 'md')
        return 'Choose a raw Mega Drive / Genesis cartridge in .md or .gen format.';
      if (result.reason.state === 'unsupported_format' && extension === 'z64')
        return 'Choose a raw Nintendo 64 cartridge in .z64, .v64, or .n64 format.';
      if (result.reason.state === 'unsupported_format' && extension === 'sfc')
        return 'Choose a raw Super Nintendo cartridge in .sfc or .smc format.';
      if (
        result.reason.state === 'unsupported_format' &&
        [
          'sms',
          'gg',
          '32x',
          'sg',
          'a26',
          'a78',
          'lnx',
          'min',
          'nds',
          'duck',
          'neo',
          'vec',
          'chf',
          'sv',
        ].includes(extension)
      )
        return `Choose a raw ${system} cartridge in .${extension} format.`;
      if (result.reason.state === 'unsupported_format' && extension === 'col')
        return 'Choose a raw ColecoVision cartridge in .col or .cv format.';
      if (result.reason.state === 'unsupported_format' && extension === 'pce')
        return 'Choose a raw PC Engine HuCard image in .pce format.';
      if (result.reason.state === 'unsupported_format' && extension === 'jag')
        return 'Choose a raw Atari Jaguar cartridge in .jag or .j64 format.';
      if (result.reason.state === 'unsupported_format' && extension === 'ngp')
        return 'Choose a raw Neo Geo Pocket cartridge in .ngp, .ngc, or .ngpc format.';
      if (result.reason.state === 'unsupported_format' && extension === 'ws')
        return 'Choose a raw WonderSwan cartridge in .ws or .wsc format.';
      if (result.reason.state === 'unsupported_format' && extension === 'vb')
        return 'Choose a raw Virtual Boy cartridge in .vb or .vboy format.';
      if (result.reason.state === 'unsupported_format' && extension === 'dsi')
        return 'Choose a raw Nintendo DSi cartridge in .nds, .dsi, or .ids format.';
      if (result.reason.state === 'unsupported_format' && extension === 'gba')
        return 'Choose a .gba cartridge or a ZIP containing one .gba cartridge.';
      if (result.reason.state === 'unsupported_format' && extension !== 'nes')
        return `Choose a .${extension} cartridge or a ZIP with one compatible .gb or .gbc cartridge.`;
      return `Could not read a supported ${system} cartridge from this file.`;
    case 'listing_unverified':
      return 'The current listing no longer matches this check. Check the file again.';
    case 'output_exists':
      return 'A file already exists at that destination. Choose a new filename.';
    case 'destination_recorded':
      return 'An earlier preparation uses this location. Choose a different filename or folder.';
    case 'invalid_output_extension':
      return `Choose a filename ending in .${result.expected}.`;
    case 'invalid_output_extensions':
      return `Choose a filename ending in ${result.allowed.map((value) => `.${value}`).join(', ')}.`;
    case 'patch_rejected':
    case 'patch_not_listed':
    case 'patch_selection_required':
    case 'patch_listings_unverified':
    case 'patch_reference_changed':
    case 'patch_download_failed':
    case 'patch_target_mismatch':
      return `Could not save a verified ${medium}.`;
  }
}

export function VerifiedCartridgeCopy({
  clientId,
  copyId,
  sourceSha256,
  listing,
  extension,
  fileName,
  service,
  exportReceipt,
  onOpened,
}: {
  clientId: string;
  copyId: string;
  sourceSha256: string;
  listing: RaListingMatch;
  extension:
    | 'nes'
    | 'gb'
    | 'gbc'
    | 'gba'
    | 'sfc'
    | 'z64'
    | 'md'
    | 'sms'
    | 'gg'
    | '32x'
    | 'sg'
    | 'a26'
    | 'a78'
    | 'lnx'
    | 'jag'
    | 'ngp'
    | 'ws'
    | 'vb'
    | 'min'
    | 'fds'
    | 'cas'
    | 'd88'
    | 'dsk'
    | 'po'
    | '2mg'
    | 'nds'
    | 'dsi'
    | 'col'
    | 'vec'
    | 'chf'
    | 'sv'
    | 'pce'
    | 'duck'
    | 'neo'
    | 'tvc'
    | 'uze'
    | 'arduboy';
  fileName: string;
  service: VerifiedCartridgeCopyClient;
  exportReceipt?: ExportPreparedCopyReceiptClient | undefined;
  onOpened: (entry: LibraryEntry) => void;
}) {
  const cache = useQueryClient();
  const system = {
    nes: 'NES',
    nds: 'Nintendo DS',
    dsi: 'Nintendo DSi',
    col: 'ColecoVision',
    vec: 'Vectrex',
    chf: 'Fairchild Channel F',
    sv: 'Watara Supervision',
    pce: 'PC Engine HuCard',
    duck: 'Mega Duck',
    arduboy: 'Arduboy',
    neo: 'consolidated Neo Geo',
    gb: 'Game Boy',
    gbc: 'Game Boy Color',
    gba: 'Game Boy Advance',
    sfc: 'Super Nintendo',
    z64: 'Nintendo 64',
    md: 'Mega Drive / Genesis',
    sms: 'Master System',
    gg: 'Game Gear',
    '32x': 'Sega 32X',
    sg: 'SG-1000',
    a26: 'Atari 2600',
    a78: 'Atari 7800',
    lnx: 'Atari Lynx',
    jag: 'Atari Jaguar',
    ngp: 'Neo Geo Pocket',
    ws: 'WonderSwan',
    vb: 'Virtual Boy',
    min: 'Pokémon Mini',
    fds: 'Famicom Disk System',
    cas: 'MSX',
    d88: 'PC-8000 / PC-8800',
    tvc: 'Elektor TV Games Computer',
    uze: 'Uzebox',
    dsk: 'Amstrad CPC',
    po: 'Apple II',
    '2mg': 'Apple II',
  }[extension];
  const actions = useRef<HTMLDivElement>(null);
  const mutationKey = ['verified-cartridge-copy', clientId, copyId] as const;
  const selectionKey = [
    ...mutationKey,
    extension,
    sourceSha256,
    listing.pageGameId,
    listing.captureSha256,
  ];
  const saveKey = [...selectionKey, 'save'];
  const outcomeKey = [...selectionKey, 'outcome'];
  const { data: outcome } = useQuery<SaveOutcome>({ queryKey: outcomeKey, queryFn: skipToken });
  const saving = useIsMutating({ mutationKey: saveKey, exact: true }) > 0;
  const busy = useIsMutating({ mutationKey }) > 0;
  const previousResult = outcome?.result;
  const sourceSuffix = fileName.split('.').at(-1)?.toLowerCase();
  const suggestedSuffix = sourceSuffix === 'ngpc' ? 'ngc' : sourceSuffix;
  const hasAlternateSuffix = extension === 'z64' || extension === 'ngp' || extension === 'ws';
  const preferredExtension = hasAlternateSuffix
    ? previousResult?.state === 'invalid_output_extension'
      ? previousResult.expected
      : suggestedSuffix
    : undefined;
  const save = useMutation({
    mutationKey: saveKey,
    mutationFn: () =>
      service.save(
        copyId,
        sourceSha256,
        listing.pageGameId,
        listing.captureSha256,
        ...(preferredExtension ? [preferredExtension] : []),
      ),
    networkMode: 'always',
    retry: false,
    onSettled: (result, error) => {
      if (result || error) cache.setQueryData<SaveOutcome>(outcomeKey, { result, error });
      if (result?.state === 'prepared') void refreshPreparedCopyHistory(cache, clientId, copyId);
    },
  });
  const opening = usePreparedCopyOpening(clientId, selectionKey, service.open, (entry) => {
    if (actions.current?.isConnected) onOpened(entry);
  });
  const exporting = usePreparedCopyReceiptExport(selectionKey, exportReceipt);
  const result = saving ? null : outcome?.result;
  const error = saving ? null : outcome?.error;
  const copy = result?.state === 'prepared' ? result.copy : null;
  const status = error
    ? errorMessage(error)
    : result
      ? saveStatus(result, extension, system)
      : null;
  const medium = mediumName(extension);
  const savingText = `Saving ${medium}…`;
  const saveAction =
    medium === 'cartridge copy' ? `Save separate ${system} copy` : `Save separate ${medium}`;

  return (
    <div className="ra-file-check">
      <div className="ra-check-actions" ref={actions}>
        <Button
          type="button"
          size="sm"
          variant="secondary"
          disabled={busy}
          focusableWhenDisabled
          onClick={() => {
            if (cache.isMutating({ mutationKey })) return;
            opening.reset();
            exporting.reset();
            save.mutate();
          }}
        >
          {saving ? savingText : saveAction}
        </Button>
        {copy && (
          <Button
            type="button"
            size="sm"
            variant="link"
            disabled={busy}
            focusableWhenDisabled
            onClick={() => opening.mutate(copy)}
          >
            {opening.isPending ? 'Checking prepared copy…' : 'Open prepared copy'}
          </Button>
        )}
        {copy && exportReceipt && (
          <Button
            type="button"
            size="sm"
            variant="link"
            disabled={busy}
            focusableWhenDisabled
            onClick={() => exporting.mutate(copy)}
          >
            {exporting.isExporting ? 'Exporting receipt…' : 'Export receipt'}
          </Button>
        )}
      </div>
      <div role="status">
        {status && <p>{status}</p>}
        {copy && (
          <>
            <p className="path-text">{displayPath(copy.output)}</p>
            <dl className="detail-facts">
              <div>
                <dt>Verified copy SHA-256</dt>
                <dd className="fingerprint">{copy.outputSha256}</dd>
              </div>
            </dl>
          </>
        )}
        {opening.status && <p>{opening.status}</p>}
        {exporting.status && <p>{exporting.status}</p>}
        {exporting.data && <p className="path-text">{displayPath(exporting.data.output)}</p>}
      </div>
    </div>
  );
}
