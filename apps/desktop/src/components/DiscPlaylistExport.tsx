import { type MutationKey, useMutation, useQueryClient } from '@tanstack/react-query';
import { useId, useState } from 'react';

import { Button } from '@/components/ui/button';

import { errorMessage } from '../lib/errors';
import type {
  DiscPlaylistReviewClient,
  ExportReviewedPlaylistClient,
} from '../lib/library-queries';

type PlaylistMembers = NonNullable<Awaited<ReturnType<DiscPlaylistReviewClient>>>['members'];

export function DiscPlaylistExport({
  copyId,
  sourceSha256,
  mutationKey,
  exporting,
  members,
  exportPlaylist,
}: {
  copyId: string;
  sourceSha256: string;
  mutationKey: MutationKey;
  exporting: boolean;
  members: PlaylistMembers;
  exportPlaylist: ExportReviewedPlaylistClient;
}) {
  const resolved = members.flatMap(({ relativePath, lineNumber, reference, verification }) =>
    reference.state === 'recorded_present' &&
    typeof relativePath === 'string' &&
    (!verification || verification === 'verified')
      ? [{ relativePath, lineNumber, copyId: reference.copyId, sha256: reference.sha256 }]
      : [],
  );
  if (resolved.length < 2 || resolved.length !== members.length) return null;
  return (
    <PlaylistOrderEditor
      copyId={copyId}
      sourceSha256={sourceSha256}
      mutationKey={mutationKey}
      exporting={exporting}
      members={resolved}
      exportPlaylist={exportPlaylist}
    />
  );
}

type ResolvedDisc = { relativePath: string; lineNumber: number; copyId: string; sha256: string };

function PlaylistOrderEditor({
  copyId,
  sourceSha256,
  mutationKey,
  exporting,
  members,
  exportPlaylist,
}: {
  copyId: string;
  sourceSha256: string;
  mutationKey: MutationKey;
  exporting: boolean;
  members: ResolvedDisc[];
  exportPlaylist: ExportReviewedPlaylistClient;
}) {
  const id = useId();
  const queryClient = useQueryClient();
  const [order, setOrder] = useState<ResolvedDisc[] | null>(null);
  const write = useMutation({
    mutationKey,
    mutationFn: (discs: ResolvedDisc[]) =>
      exportPlaylist(
        copyId,
        sourceSha256,
        discs.map(({ copyId: discCopyId, sha256 }) => ({ copyId: discCopyId, sha256 })),
      ),
    networkMode: 'always',
    retry: false,
  });

  function toggleOrder() {
    write.reset();
    setOrder(order ? null : members);
  }

  function moveDisc(from: number, to: number) {
    if (!order) return;
    const next = order.slice();
    const [disc] = next.splice(from, 1);
    if (!disc) return;
    next.splice(to, 0, disc);
    setOrder(next);
    write.reset();
  }

  return (
    <div className="disc-playlist-export">
      <Button
        variant="secondary"
        size="sm"
        aria-expanded={order !== null}
        aria-controls={order ? id : undefined}
        onClick={toggleOrder}
        disabled={exporting}
        focusableWhenDisabled
      >
        {order ? 'Close disc reorder' : 'Reorder discs'}
      </Button>
      {order && (
        <div id={id}>
          <ol className="disc-playlist-members" aria-label="New disc order">
            {order.map((disc, index) => (
              <li key={disc.lineNumber}>
                <strong className="path-text whitespace-pre-wrap">{disc.relativePath}</strong>
                <div className="disc-review-actions">
                  <Button
                    variant="secondary"
                    size="sm"
                    aria-label={`Move earlier, disc ${index + 1}`}
                    disabled={index === 0 || exporting}
                    focusableWhenDisabled
                    onClick={() => moveDisc(index, index - 1)}
                  >
                    Move earlier
                  </Button>
                  <Button
                    variant="secondary"
                    size="sm"
                    aria-label={`Move later, disc ${index + 1}`}
                    disabled={index === order.length - 1 || exporting}
                    focusableWhenDisabled
                    onClick={() => moveDisc(index, index + 1)}
                  >
                    Move later
                  </Button>
                </div>
              </li>
            ))}
          </ol>
          <p>Choose a new M3U file in the registered folder that contains these discs.</p>
          <Button
            size="sm"
            disabled={exporting}
            focusableWhenDisabled
            onClick={() => {
              if (!queryClient.isMutating({ mutationKey, exact: true })) write.mutate(order);
            }}
          >
            Save new playlist…
          </Button>
          <div className="status-text" role="status">
            {exporting && 'Saving the new playlist…'}
            {write.isError && errorMessage(write.error)}
            {write.data && (
              <>
                <p>
                  Saved <span className="path-text">{write.data.output}</span>. Rescan the folder to
                  add it to Library.
                </p>
                {write.data.directorySyncError && (
                  <p>The system could not confirm the write to the destination folder.</p>
                )}
              </>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
