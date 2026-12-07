import type { LibraryEntry } from '@rabbitden/contracts';
import {
  type MutationFilters,
  useIsMutating,
  useMutation,
  useQueryClient,
} from '@tanstack/react-query';
import { useRef } from 'react';

import { Button } from '@/components/ui/button';

import { ApplicationError, errorMessage } from '../lib/errors';
import type {
  ChdParentComparisonClient,
  CueSheetReviewClient,
  DiscCcdReviewClient,
  DiscChdReviewClient,
  DiscGdiReviewClient,
  DiscMdsReviewClient,
  DiscPbpReviewClient,
  DiscPlaylistReviewClient,
  DiscPlaylistTracksClient,
  DiscTocReviewClient,
  DiscUsbExtremeReviewClient,
  DiscWbfsReviewClient,
  ExportReviewedPlaylistClient,
} from '../lib/library-queries';
import { ChdParentComparison } from './ChdParentComparison';
import { DiscPlaylistExport } from './DiscPlaylistExport';

const referenceStatus = {
  unusable_path: 'Use a relative path in this folder.',
  unsupported_format: 'Unsupported disc format.',
  unindexed: 'File not in Library. Rescan the folder.',
  recorded_missing: 'Missing at last scan.',
  recorded_present: 'Present at last scan.',
} as const;

const verificationStatus = {
  verified: 'bytes match the last scan.',
  changed: 'bytes changed since the last scan.',
  unavailable: 'bytes could not be read.',
} as const;

const manifestNames = {
  m3u: {
    subject: 'playlist',
    title: 'Disc playlist',
    verify: { action: 'Verify disc files', pending: 'Verifying disc files…' },
  },
  cue: {
    subject: 'CUE sheet',
    title: 'CUE sheet',
    verify: { action: 'Verify track files', pending: 'Verifying CUE track files…' },
  },
  gdi: {
    subject: 'GDI file',
    title: 'GDI file',
    verify: { action: 'Verify track files', pending: 'Verifying GDI track files…' },
  },
  chd: { subject: 'CHD header', title: 'CHD header', verify: null },
  pbp: { subject: 'PlayStation disc layout', title: 'PlayStation PBP', verify: null },
  toc: {
    subject: 'TOC file',
    title: 'TOC file',
    verify: { action: 'Verify track files', pending: 'Verifying TOC track files…' },
  },
  ccd: {
    subject: 'CloneCD file',
    title: 'CloneCD image',
    verify: { action: 'Verify image files', pending: 'Verifying CloneCD image files…' },
  },
  mds: {
    subject: 'MDS file',
    title: 'MDS image',
    verify: { action: 'Verify data file', pending: 'Verifying MDF data…' },
  },
  wbfs: {
    subject: 'WBFS image',
    title: 'WBFS image',
    verify: { action: 'Verify continuation files', pending: 'Verifying WBFS continuation files…' },
  },
} as const;

type ReviewResult = NonNullable<
  Awaited<
    ReturnType<
      | CueSheetReviewClient
      | DiscCcdReviewClient
      | DiscChdReviewClient
      | DiscGdiReviewClient
      | DiscMdsReviewClient
      | DiscPbpReviewClient
      | DiscPlaylistReviewClient
      | DiscPlaylistTracksClient
      | DiscTocReviewClient
      | DiscWbfsReviewClient
    >
  >
>;
type ReviewClient = (
  copyId: string,
  sourceSha256: string,
  verifyFiles?: boolean,
) => Promise<ReviewResult | null>;
type FileReviewAction = 'inventory' | 'files';
type ReviewAction = FileReviewAction | 'tracks';
const isFileVerification: NonNullable<MutationFilters['predicate']> = ({ state }) => {
  const { variables } = state;
  return (
    variables === 'files' ||
    variables === 'tracks' ||
    (typeof variables === 'object' &&
      variables !== null &&
      'action' in variables &&
      variables.action === 'files')
  );
};
type CueReview = NonNullable<Awaited<ReturnType<CueSheetReviewClient>>>;

function CueFiles({ result }: { result: CueReview }) {
  return (
    <>
      <ol className="disc-playlist-members" aria-label="CUE file order">
        {result.files.map((file) => (
          <li key={file.lineNumber}>
            <strong className="path-text whitespace-pre-wrap">
              {file.relativePath ?? `Line ${file.lineNumber}`}
            </strong>
            <p>
              {file.fileType} · {referenceStatus[file.reference.state]}
            </p>
            {file.verification && <p>Track {verificationStatus[file.verification]}</p>}
            {file.tracks.length > 0 && (
              <ul className="cue-tracks">
                {file.tracks.map((track) => (
                  <li key={track.lineNumber}>
                    Track {String(track.trackNumber).padStart(2, '0')} · {track.mode}
                    {track.indexes.length > 0 && (
                      <p>
                        {track.indexes
                          .map(
                            (index) =>
                              `Index ${String(index.indexNumber).padStart(2, '0')} at ${index.fileTime}`,
                          )
                          .join(' · ')}
                      </p>
                    )}
                  </li>
                ))}
              </ul>
            )}
          </li>
        ))}
      </ol>
      {result.trackIssues.length > 0 && (
        <ul className="cue-issues" aria-label="CUE sheet issues">
          {result.trackIssues.map((issue) => (
            <li key={issue.lineNumber}>
              Invalid {issue.state === 'invalid_track' ? 'TRACK' : 'INDEX'} on line{' '}
              {issue.lineNumber}.
            </li>
          ))}
        </ul>
      )}
    </>
  );
}

type GdiReview = NonNullable<Awaited<ReturnType<DiscGdiReviewClient>>>;

function gdiExtentSummary(extent: NonNullable<GdiReview['tracks'][number]['fileExtent']>) {
  switch (extent.state) {
    case 'offset_beyond_end': {
      const bytes = BigInt(extent.fileBytes);
      return `File offset is past the end of the file. Verified length is ${bytes.toLocaleString()} ${bytes === 1n ? 'byte' : 'bytes'}.`;
    }
    case 'no_complete_sector': {
      const bytes = BigInt(extent.remainingBytes);
      return `No complete sectors. ${bytes.toLocaleString()} ${bytes === 1n ? 'byte remains' : 'bytes remain'} after the offset.`;
    }
    case 'sectors': {
      const sectors = BigInt(extent.completeSectors);
      const trailing = BigInt(extent.trailingBytes);
      return `${sectors.toLocaleString()} complete ${sectors === 1n ? 'sector' : 'sectors'} · ${trailing.toLocaleString()} trailing ${trailing === 1n ? 'byte' : 'bytes'}`;
    }
  }
}

function GdiTracks({ result }: { result: GdiReview }) {
  return (
    <ol className="disc-playlist-members" aria-label="GDI track order">
      {result.tracks.map((track) => (
        <li key={track.lineNumber} value={track.trackNumber}>
          <strong className="path-text whitespace-pre-wrap">
            {track.relativePath ?? `Line ${track.lineNumber}`}
          </strong>
          <p>
            {track.reference.state === 'unsupported_format'
              ? 'Unsupported track type or sector size.'
              : referenceStatus[track.reference.state]}
          </p>
          {track.verification && <p>Track {verificationStatus[track.verification]}</p>}
          <p>
            {track.trackType === 0
              ? 'Audio'
              : track.trackType === 4
                ? 'Data'
                : `Type ${track.trackType}`}{' '}
            · {track.sectorSize} bytes per sector
          </p>
          <p>
            Start sector {track.startSector} · File offset {track.fileOffset} bytes
          </p>
          {track.fileExtent && <p>{gdiExtentSummary(track.fileExtent)}</p>}
        </li>
      ))}
    </ol>
  );
}

type TocReview = NonNullable<Awaited<ReturnType<DiscTocReviewClient>>>;

function tocSourceIssue(issue: TocReview['sourceIssues'][number]) {
  switch (issue.state) {
    case 'invalid_file':
      return `Use a quoted filename on line ${issue.lineNumber}.`;
    case 'file_before_track':
      return `Move the file declaration on line ${issue.lineNumber} after a TRACK declaration.`;
    case 'unsupported_input':
      return `The ${issue.directive} source on line ${issue.lineNumber} needs a regular file.`;
  }
}

function TocTracks({ result }: { result: TocReview }) {
  return (
    <>
      <ol className="disc-playlist-members" aria-label="TOC track order">
        {result.tracks.map((track) => (
          <li key={track.trackNumber} value={track.trackNumber}>
            <strong>
              {track.subchannelMode ? `${track.mode} · ${track.subchannelMode}` : track.mode}
            </strong>
            {track.files.length > 0 && (
              <ul className="cue-tracks">
                {track.files.map((file, index) => (
                  <li key={`${file.lineNumber}:${index}`}>
                    <strong className="path-text whitespace-pre-wrap">
                      {file.relativePath ?? `Line ${file.lineNumber}`}
                    </strong>
                    <p>
                      {file.directive} · {referenceStatus[file.reference.state]}
                    </p>
                    {file.verification && <p>Track {verificationStatus[file.verification]}</p>}
                  </li>
                ))}
              </ul>
            )}
          </li>
        ))}
      </ol>
      {result.sourceIssues.length > 0 && (
        <ul className="cue-issues" aria-label="TOC file issues">
          {result.sourceIssues.map((issue, index) => (
            <li key={`${issue.lineNumber}:${index}`}>{tocSourceIssue(issue)}</li>
          ))}
        </ul>
      )}
    </>
  );
}

function ChdHeader({ result }: { result: NonNullable<Awaited<ReturnType<DiscChdReviewClient>>> }) {
  return (
    <dl className="detail-facts">
      <div>
        <dt>Logical size</dt>
        <dd>{BigInt(result.logicalBytes).toLocaleString()} bytes</dd>
      </div>
      <div>
        <dt>Hunk size</dt>
        <dd>{result.hunkBytes.toLocaleString()} bytes</dd>
      </div>
      <div>
        <dt>Unit size</dt>
        <dd>{result.unitBytes.toLocaleString()} bytes</dd>
      </div>
      <div>
        <dt>Compression</dt>
        <dd>{result.compression.join(', ') || 'Uncompressed'}</dd>
      </div>
      <div>
        <dt>{result.parentSha1 ? 'Required parent SHA-1' : 'Parent image'}</dt>
        <dd className={result.parentSha1 ? 'fingerprint' : undefined}>
          {result.parentSha1 ?? 'No parent required'}
        </dd>
      </div>
      {result.sha1 && (
        <div>
          <dt>Declared image SHA-1</dt>
          <dd className="fingerprint">{result.sha1}</dd>
        </div>
      )}
      {result.dataSha1 && (
        <div>
          <dt>Declared data SHA-1</dt>
          <dd className="fingerprint">{result.dataSha1}</dd>
        </div>
      )}
    </dl>
  );
}

type CcdReview = NonNullable<Awaited<ReturnType<DiscCcdReviewClient>>>;
type MdsReview = NonNullable<Awaited<ReturnType<DiscMdsReviewClient>>>;
type WbfsReview = NonNullable<Awaited<ReturnType<DiscWbfsReviewClient>>>;
type UsbExtremeReview = NonNullable<Awaited<ReturnType<DiscUsbExtremeReviewClient>>>;
const wbfsExtentStatus = {
  shorter_than_declared: 'The contiguous files are shorter than the declared length.',
  matches_declared_length: 'The contiguous files match the declared length.',
  longer_than_declared: 'The contiguous files are longer than the declared length.',
} as const satisfies Record<WbfsReview['extent'], string>;

function DiscSidecarFiles({
  label,
  files,
  ordered = false,
}: {
  label: string;
  files:
    | CcdReview['data']['files']
    | MdsReview['files']
    | WbfsReview['continuations']
    | NonNullable<UsbExtremeReview['selected']>['parts'];
  ordered?: boolean;
}) {
  const List = ordered ? 'ol' : 'ul';
  return (
    <List
      aria-label={label}
      className={`grid gap-2 pl-4 ${ordered ? 'list-decimal' : 'list-disc'}`}
    >
      {files.map((file) => (
        <li
          key={file.relativePath ?? file.reference.state}
          value={'number' in file ? file.number : undefined}
        >
          {file.relativePath !== null && (
            <p className="path-text whitespace-pre-wrap">{file.relativePath}</p>
          )}
          <p>{referenceStatus[file.reference.state]}</p>
          {file.verification && <p>File {verificationStatus[file.verification]}</p>}
        </li>
      ))}
    </List>
  );
}

function CloneCdFiles({ result }: { result: CcdReview }) {
  const sidecars = [
    { label: 'Disc data', ...result.data },
    { label: 'Subchannel data', ...result.subchannel },
  ];
  return (
    <dl className="detail-facts">
      {sidecars.map(({ label, expectedPath, files }) => (
        <div key={label}>
          <dt>{label}</dt>
          <dd>
            {files.length === 0 ? (
              <>
                <p className="path-text whitespace-pre-wrap">{expectedPath}</p>
                <p>No matching file in the saved inventory.</p>
              </>
            ) : (
              <DiscSidecarFiles label={label} files={files} />
            )}
          </dd>
        </div>
      ))}
    </dl>
  );
}

function MdsFiles({ result }: { result: MdsReview }) {
  return (
    <dl className="detail-facts">
      <div>
        <dt>Declared filename</dt>
        <dd>
          <p className="path-text whitespace-pre-wrap">{result.declaredName}</p>
        </dd>
      </div>
      <div>
        <dt>Disc data</dt>
        <dd>
          <DiscSidecarFiles label="Disc data" files={result.files} />
        </dd>
      </div>
    </dl>
  );
}

function WbfsFiles({ result }: { result: WbfsReview }) {
  return (
    <dl className="detail-facts">
      <div>
        <dt>Declared length</dt>
        <dd>{BigInt(result.declaredBytes).toLocaleString()} bytes</dd>
      </div>
      <div>
        <dt>
          {result.continuationVerificationRequested
            ? 'Contiguous verified length'
            : 'Contiguous indexed length'}
        </dt>
        <dd>{BigInt(result.contiguousBytes).toLocaleString()} bytes</dd>
      </div>
      {result.continuations.length > 0 && (
        <div>
          <dt>Continuation files</dt>
          <dd>
            <DiscSidecarFiles label="Continuation files" files={result.continuations} ordered />
          </dd>
        </div>
      )}
    </dl>
  );
}

type PlaylistTrackReview = NonNullable<Awaited<ReturnType<DiscPlaylistTracksClient>>>;

function PlaylistMemberTracks({ result }: { result: PlaylistTrackReview['trackReviews'][string] }) {
  switch (result.state) {
    case 'ccd':
      return <CloneCdFiles result={result.review} />;
    case 'cue':
      return <CueFiles result={result.review} />;
    case 'gdi':
      return <GdiTracks result={result.review} />;
    case 'mds':
      return <MdsFiles result={result.review} />;
    case 'toc':
      return <TocTracks result={result.review} />;
    case 'chd':
      return <ChdHeader result={result.review} />;
    case 'descriptor_changed':
      return <p>Disc descriptor changed. Rescan its folder before verifying again.</p>;
    case 'failed':
      return <p>{result.message}</p>;
  }
}

function PlaylistFiles({
  result,
}: {
  result: PlaylistTrackReview | NonNullable<Awaited<ReturnType<DiscPlaylistReviewClient>>>;
}) {
  return (
    <ol className="disc-playlist-members" aria-label="Playlist order">
      {result.members.map((member) => {
        const tracks =
          'trackReviews' in result && 'copyId' in member.reference
            ? result.trackReviews[member.reference.copyId]
            : undefined;
        return (
          <li key={member.lineNumber}>
            <strong className="path-text whitespace-pre-wrap">
              {member.relativePath ?? `Line ${member.lineNumber}`}
            </strong>
            <p>{referenceStatus[member.reference.state]}</p>
            {member.verification && <p>Disc file {verificationStatus[member.verification]}</p>}
            {tracks && <PlaylistMemberTracks result={tracks} />}
          </li>
        );
      })}
    </ol>
  );
}

export function DiscManifestDetails({
  clientId,
  entry,
  review,
  compareChdParent,
  verifyPlaylistTracks,
  exportPlaylist,
  kind,
  onPlayStationVerified,
}: {
  clientId: string;
  entry: LibraryEntry;
  review: ReviewClient;
  compareChdParent: ChdParentComparisonClient | null;
  verifyPlaylistTracks: DiscPlaylistTracksClient | null;
  exportPlaylist: ExportReviewedPlaylistClient | undefined;
  kind: keyof typeof manifestNames;
  onPlayStationVerified: () => void;
}) {
  const { subject, title, verify } = manifestNames[kind];
  const queryClient = useQueryClient();
  const manifestReviews = ['disc-manifest-review', clientId] as const;
  const mutationKey = [...manifestReviews, entry.id, entry.sha256] as const;
  const currentReview = { mutationKey, exact: true };
  const fileVerification: MutationFilters = {
    mutationKey: manifestReviews,
    predicate: isFileVerification,
  };
  const reviewing = useIsMutating(currentReview) > 0;
  const exportKey = ['disc-playlist-export', clientId, entry.id] as const;
  const playlistExport = { mutationKey: exportKey, exact: true };
  const exporting = useIsMutating(playlistExport) > 0;
  const comparisonKey = ['chd-parent-comparison', clientId, entry.id, entry.sha256] as const;
  const parentComparison = { mutationKey: comparisonKey, exact: true };
  const comparingParent = useIsMutating(parentComparison) > 0;
  const verifyingFiles = useIsMutating(fileVerification) > 0;
  const available = entry.availability === 'present';
  const inspection = useMutation<ReviewResult | null, Error, ReviewAction>({
    mutationKey,
    mutationFn: (action) => {
      if (action === 'tracks')
        return verifyPlaylistTracks?.(entry.id, entry.sha256) ?? Promise.resolve(null);
      return action === 'files'
        ? review(entry.id, entry.sha256, true)
        : review(entry.id, entry.sha256);
    },
    networkMode: 'always',
    retry: false,
    onSuccess: (result) => {
      if (result && 'discHeaderOffsets' in result) onPlayStationVerified();
    },
  });
  const inspect = (action: ReviewAction) => {
    if (
      queryClient.isMutating(parentComparison) ||
      queryClient.isMutating(currentReview) ||
      queryClient.isMutating(playlistExport)
    )
      return;
    if (action !== 'inventory' && queryClient.isMutating(fileVerification)) return;
    inspection.mutate(action);
  };
  const checkingFiles = reviewing && inspection.variables === 'files';
  const result = available && !reviewing && inspection.isSuccess ? inspection.data : null;
  let status = '';
  if (!available) status = `${title} missing at last scan.`;
  else if (reviewing && inspection.variables === 'tracks')
    status = 'Verifying tracks and sidecars…';
  else if (checkingFiles && verify) status = verify.pending;
  else if (reviewing) status = `Reviewing ${subject}…`;
  else if (inspection.isError) {
    status =
      kind === 'pbp' &&
      inspection.error instanceof ApplicationError &&
      inspection.error.code === 'library_changed'
        ? 'The PBP changed. Rescan its folder and review the file again.'
        : errorMessage(inspection.error);
  } else if (result) {
    if ('members' in result) {
      const count = result.members.length;
      status = `${count} playlist ${count === 1 ? 'entry' : 'entries'}.`;
    } else if ('trackIssues' in result) {
      const count = result.files.length;
      status = `${count} CUE file ${count === 1 ? 'reference' : 'references'}.`;
    } else if ('tracks' in result) {
      const count = result.tracks.length;
      const format = 'sourceIssues' in result ? 'TOC' : 'GDI';
      status = `${count} ${format} ${count === 1 ? 'track' : 'tracks'}.`;
    } else if ('discHeaderOffsets' in result) {
      const count = result.discHeaderOffsets.length;
      status = `${count} declared ${count === 1 ? 'disc' : 'discs'} in the verified file.`;
    } else if ('subchannel' in result) {
      status = `CloneCD version ${result.version}.`;
    } else if ('declaredName' in result) {
      status = `MDS version ${result.version.join('.')}.`;
    } else if ('continuations' in result) {
      status = wbfsExtentStatus[result.extent];
    } else {
      status = `CHD v${result.version} header from the verified file.`;
    }
  } else if (inspection.isSuccess) status = `${title} review is unavailable on this device.`;

  return (
    <section className="detail-section" aria-label={title}>
      <div className="section-title">
        <h4>{title}</h4>
      </div>
      <div className="disc-review-actions">
        <Button
          variant="secondary"
          size="sm"
          disabled={!available || reviewing || comparingParent || exporting}
          focusableWhenDisabled
          onClick={() => inspect('inventory')}
        >
          Review {subject}
        </Button>
        {verify && (
          <Button
            variant="secondary"
            size="sm"
            disabled={!available || reviewing || verifyingFiles || exporting}
            focusableWhenDisabled
            onClick={() => inspect('files')}
          >
            {verify.action}
          </Button>
        )}
        {verifyPlaylistTracks && (
          <Button
            variant="secondary"
            size="sm"
            disabled={!available || reviewing || verifyingFiles || exporting}
            focusableWhenDisabled
            onClick={() => inspect('tracks')}
          >
            Verify tracks and sidecars
          </Button>
        )}
      </div>
      <p className="status-text disc-playlist-status" role="status">
        {status}
      </p>
      {result && 'members' in result && (
        <>
          <PlaylistFiles result={result} />
          {exportPlaylist && (
            <DiscPlaylistExport
              copyId={entry.id}
              sourceSha256={entry.sha256}
              mutationKey={exportKey}
              exporting={exporting}
              members={result.members}
              exportPlaylist={exportPlaylist}
            />
          )}
        </>
      )}
      {result && 'trackIssues' in result && <CueFiles result={result} />}
      {result && 'sourceIssues' in result && <TocTracks result={result} />}
      {result && 'tracks' in result && !('sourceIssues' in result) && <GdiTracks result={result} />}
      {result && 'discHeaderOffsets' in result && (
        <ol className="disc-playlist-members" aria-label="PlayStation disc order">
          {result.discHeaderOffsets.map((offset, index) => (
            <li key={offset}>
              <strong>Disc {index + 1}</strong>
              <p>Header offset {BigInt(offset).toLocaleString()} bytes</p>
            </li>
          ))}
        </ol>
      )}
      {result && 'subchannel' in result && <CloneCdFiles result={result} />}
      {result && 'declaredName' in result && <MdsFiles result={result} />}
      {result && 'continuations' in result && <WbfsFiles result={result} />}
      {result && 'logicalBytes' in result && (
        <>
          <ChdHeader result={result} />
          {result.parentSha1 && compareChdParent && (
            <ChdParentComparison
              mutationKey={comparisonKey}
              copyId={entry.id}
              sourceSha256={entry.sha256}
              compare={compareChdParent}
            />
          )}
        </>
      )}
    </section>
  );
}

const usbExtremeEntryStatus = {
  invalid_record: 'Invalid configuration entry.',
  unsupported_title: 'The title contains unsupported characters.',
  unsupported_part_count: 'Unsupported file count.',
} as const;

export function UsbExtremeDetails({
  clientId,
  entry,
  review,
}: {
  clientId: string;
  entry: LibraryEntry;
  review: DiscUsbExtremeReviewClient;
}) {
  const queryClient = useQueryClient();
  const manifestReviews = ['disc-manifest-review', clientId] as const;
  const mutationKey = [...manifestReviews, entry.id, entry.sha256] as const;
  const currentReview = { mutationKey, exact: true };
  const fileVerification: MutationFilters = {
    mutationKey: manifestReviews,
    predicate: isFileVerification,
  };
  const pending = useIsMutating(currentReview) > 0;
  const verifyingFiles = useIsMutating(fileVerification) > 0;
  const available = entry.availability === 'present';
  const reviewButton = useRef<HTMLButtonElement>(null);
  const entryList = useRef<HTMLOListElement>(null);
  const inventory = useMutation({
    mutationKey,
    mutationFn: () => review(entry.id, entry.sha256),
    networkMode: 'always',
    retry: false,
  });
  const files = useMutation({
    mutationKey,
    mutationFn: ({ action, number }: { action: FileReviewAction; number: number }) =>
      review(entry.id, entry.sha256, number, action === 'files'),
    networkMode: 'always',
    retry: false,
    onError: () => {
      if (entryList.current?.contains(document.activeElement)) reviewButton.current?.focus();
      inventory.reset();
    },
  });
  const entries = available && inventory.isSuccess ? inventory.data?.entries : undefined;
  const result = available && files.isSuccess ? files.data?.selected : undefined;
  const reviewInventory = () => {
    if (queryClient.isMutating(currentReview)) return;
    files.reset();
    inventory.mutate();
  };
  const reviewEntry = (number: number) => {
    if (queryClient.isMutating(currentReview)) return;
    files.mutate({ action: 'inventory', number });
  };
  const verifyEntry = () => {
    if (
      !result ||
      queryClient.isMutating(currentReview) ||
      queryClient.isMutating(fileVerification)
    )
      return;
    files.mutate({ action: 'files', number: result.entryNumber });
  };
  let status = '';
  if (!available) status = 'USBExtreme configuration missing at last scan.';
  else if (inventory.isPending) status = 'Reviewing USBExtreme configuration…';
  else if (files.isPending) {
    status =
      files.variables?.action === 'files' ? 'Verifying split files…' : 'Reviewing split files…';
  } else if (inventory.isError) status = errorMessage(inventory.error);
  else if (files.isError) status = errorMessage(files.error);
  else if (entries?.length === 0) status = 'No USBExtreme entries.';
  else if (result) {
    status = `Entry ${result.entryNumber} · ${result.parts.length} split ${result.parts.length === 1 ? 'file' : 'files'}.`;
  } else if ((inventory.isSuccess && !entries) || (files.isSuccess && !result)) {
    status = 'USBExtreme review is unavailable on this device.';
  }

  return (
    <section className="detail-section" aria-label="USBExtreme configuration">
      <div className="section-title">
        <h4>USBExtreme configuration</h4>
      </div>
      <div className="disc-review-actions">
        <Button
          variant="secondary"
          size="sm"
          disabled={!available || pending}
          focusableWhenDisabled
          ref={reviewButton}
          onClick={reviewInventory}
        >
          Review USBExtreme configuration
        </Button>
      </div>
      <p className="status-text disc-playlist-status" role="status">
        {status}
      </p>
      {entries && entries.length > 0 && (
        <ol ref={entryList} className="disc-playlist-members" aria-label="USBExtreme entry order">
          {entries.map((disc) => (
            <li key={disc.number} value={disc.number}>
              {disc.state === 'disc' ? (
                <>
                  <Button
                    variant="secondary"
                    size="sm"
                    className="h-auto min-h-8 text-left [overflow-wrap:anywhere] whitespace-pre-wrap"
                    disabled={pending}
                    focusableWhenDisabled
                    aria-pressed={files.variables?.number === disc.number}
                    aria-label={`Review entry ${disc.number}, ${disc.title}`}
                    onClick={() => reviewEntry(disc.number)}
                  >
                    {disc.title}
                  </Button>
                  <p>
                    {disc.startup} · {disc.media.toUpperCase()} · {disc.partCount}{' '}
                    {disc.partCount === 1 ? 'file' : 'files'}
                  </p>
                </>
              ) : (
                <p>{usbExtremeEntryStatus[disc.state]}</p>
              )}
              {(result?.entryNumber === disc.number ||
                (files.isPending &&
                  files.variables.action === 'files' &&
                  files.variables.number === disc.number)) && (
                <div className="grid gap-2">
                  <Button
                    variant="secondary"
                    size="sm"
                    className="justify-self-start"
                    disabled={pending || verifyingFiles}
                    focusableWhenDisabled
                    onClick={verifyEntry}
                  >
                    Verify split files
                  </Button>
                  {result && <DiscSidecarFiles label="Split files" files={result.parts} ordered />}
                </div>
              )}
            </li>
          ))}
        </ol>
      )}
    </section>
  );
}
