import type { LibraryEntry } from '@rabbitden/contracts';
import { useIsMutating, useMutation } from '@tanstack/react-query';

import { Button } from '@/components/ui/button';

import { errorMessage } from '../lib/errors';
import type { CueSheetReviewClient, DiscPlaylistReviewClient } from '../lib/library-queries';

const referenceStatus = {
  unusable_path: 'Use a relative path in this folder.',
  unsupported_format: 'Unsupported disc format.',
  unindexed: 'File not in Library. Rescan the folder.',
  recorded_missing: 'Missing at last scan.',
  recorded_present: 'Present at last scan.',
} as const;

type ReviewClient = CueSheetReviewClient | DiscPlaylistReviewClient;
type ReviewResult = NonNullable<Awaited<ReturnType<ReviewClient>>>;
type CueReview = NonNullable<Awaited<ReturnType<CueSheetReviewClient>>>;

function CueFiles({ result }: { result: CueReview }) {
  return (
    <>
      <ol className="disc-playlist-members" aria-label="CUE file order">
        {result.files.map((file) => (
          <li key={file.lineNumber}>
            <strong>{file.relativePath ?? `Line ${file.lineNumber}`}</strong>
            <p>
              {file.fileType} · {referenceStatus[file.reference.state]}
            </p>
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

export function DiscManifestDetails({
  clientId,
  entry,
  review,
  cue,
}: {
  clientId: string;
  entry: LibraryEntry;
  review: ReviewClient;
  cue: boolean;
}) {
  const subject = cue ? 'CUE sheet' : 'playlist';
  const title = cue ? 'CUE sheet' : 'Disc playlist';
  const mutationKey = ['disc-manifest-review', clientId, entry.id, entry.sha256] as const;
  const reviewing = useIsMutating({ mutationKey, exact: true }) > 0;
  const available = entry.availability === 'present';
  const inspection = useMutation<ReviewResult | null>({
    mutationKey,
    mutationFn: () => review(entry.id, entry.sha256),
    networkMode: 'always',
    retry: false,
  });
  const result = available && !reviewing && inspection.isSuccess ? inspection.data : null;
  let status = '';
  if (!available) status = `${title} missing at last scan.`;
  else if (reviewing) status = `Reviewing ${subject}…`;
  else if (inspection.isError) status = errorMessage(inspection.error);
  else if (result) {
    if ('members' in result) {
      const count = result.members.length;
      status = `${count} playlist ${count === 1 ? 'entry' : 'entries'}.`;
    } else {
      const count = result.files.length;
      status = `${count} CUE file ${count === 1 ? 'reference' : 'references'}.`;
    }
  } else if (inspection.isSuccess) status = `${title} review is unavailable on this device.`;

  return (
    <section className="detail-section" aria-label={title}>
      <div className="section-title">
        <h4>{title}</h4>
      </div>
      <Button
        variant="secondary"
        size="sm"
        disabled={!available || reviewing}
        focusableWhenDisabled
        onClick={() => inspection.mutate()}
      >
        Review {subject}
      </Button>
      <p className="status-text disc-playlist-status" role="status">
        {status}
      </p>
      {result && 'members' in result && (
        <ol className="disc-playlist-members" aria-label="Playlist order">
          {result.members.map((member) => (
            <li key={member.lineNumber}>
              <strong>{member.relativePath ?? `Line ${member.lineNumber}`}</strong>
              <p>{referenceStatus[member.reference.state]}</p>
            </li>
          ))}
        </ol>
      )}
      {result && 'files' in result && <CueFiles result={result} />}
    </section>
  );
}
