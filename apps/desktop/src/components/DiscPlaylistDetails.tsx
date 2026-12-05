import type { LibraryEntry } from '@rabbitden/contracts';
import { useIsMutating, useMutation } from '@tanstack/react-query';

import { Button } from '@/components/ui/button';

import { errorMessage } from '../lib/errors';
import type { DiscPlaylistReviewClient } from '../lib/library-queries';

const referenceStatus = {
  unusable_path: 'Use a relative path in this folder.',
  unsupported_format: 'Unsupported disc format.',
  unindexed: 'File not in Library. Rescan the folder.',
  recorded_missing: 'Missing at last scan.',
  recorded_present: 'Present at last scan.',
} as const;

export function DiscPlaylistDetails({
  clientId,
  entry,
  review,
}: {
  clientId: string;
  entry: LibraryEntry;
  review: DiscPlaylistReviewClient;
}) {
  const mutationKey = ['disc-playlist-review', clientId, entry.id, entry.sha256] as const;
  const reviewing = useIsMutating({ mutationKey, exact: true }) > 0;
  const available = entry.availability === 'present';
  const inspection = useMutation({
    mutationKey,
    mutationFn: () => review(entry.id, entry.sha256),
    networkMode: 'always',
    retry: false,
  });
  const result = available && !reviewing && inspection.isSuccess ? inspection.data : null;
  let status = '';
  if (!available) status = 'Playlist missing at last scan.';
  else if (reviewing) status = 'Reviewing playlist…';
  else if (inspection.isError) status = errorMessage(inspection.error);
  else if (result) {
    const count = result.members.length;
    status = `${count} playlist ${count === 1 ? 'entry' : 'entries'}.`;
  } else if (inspection.isSuccess) status = 'Playlist review is unavailable on this device.';

  return (
    <section className="detail-section" aria-label="Disc playlist">
      <div className="section-title">
        <h4>Disc playlist</h4>
      </div>
      <Button
        variant="secondary"
        size="sm"
        disabled={!available || reviewing}
        focusableWhenDisabled
        onClick={() => inspection.mutate()}
      >
        Review playlist
      </Button>
      <p className="status-text disc-playlist-status" role="status">
        {status}
      </p>
      {result && (
        <ol className="disc-playlist-members" aria-label="Playlist order">
          {result.members.map((member) => (
            <li key={member.lineNumber}>
              <strong>{member.relativePath ?? `Line ${member.lineNumber}`}</strong>
              <p>{referenceStatus[member.reference.state]}</p>
            </li>
          ))}
        </ol>
      )}
    </section>
  );
}
