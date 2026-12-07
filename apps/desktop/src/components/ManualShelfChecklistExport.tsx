import { useIsMutating, useMutation, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';

import { Button } from '@/components/ui/button';
import {
  Sheet,
  SheetClose,
  SheetContent,
  SheetDescription,
  SheetTitle,
  SheetTrigger,
} from '@/components/ui/sheet';

import { errorMessage } from '../lib/errors';
import { applicationKeys, type ShelfChecklistExportClient } from '../lib/library-queries';

export function ManualShelfChecklistExport({
  clientId,
  shelfId,
  shownRevision,
  saveReference,
}: {
  clientId: string;
  shelfId: string;
  shownRevision: number | null;
  saveReference: ShelfChecklistExportClient;
}) {
  const [revision, setRevision] = useState<number | null>(null);
  const [includePrivateNote, setIncludePrivateNote] = useState(false);
  const cache = useQueryClient();
  const mutationKey = [...applicationKeys.manualShelves(clientId), 'export-checklist', shelfId];
  const busy = useIsMutating({ mutationKey, exact: true }) > 0;
  const write = useMutation({
    mutationKey,
    mutationFn: (request: { revision: number; includePrivateNote: boolean }) =>
      saveReference(shelfId, request.revision, request.includePrivateNote),
    networkMode: 'always',
    retry: false,
    gcTime: 0,
  });

  return (
    <Sheet
      open={revision !== null}
      onOpenChange={(open, event) => {
        if (cache.isMutating({ mutationKey, exact: true })) {
          event.cancel();
          return;
        }
        write.reset();
        setIncludePrivateNote(false);
        setRevision(open ? shownRevision : null);
      }}
    >
      <SheetTrigger
        disabled={shownRevision === null}
        render={
          <Button
            type="button"
            size="sm"
            variant="secondary"
            aria-label="Export offline reference"
          />
        }
      >
        Export offline reference
      </SheetTrigger>
      <SheetContent className="manual-shelf-checklist-export" showCloseButton={false}>
        <SheetTitle>Export offline reference</SheetTitle>
        <SheetDescription>
          Save revision {revision} as a draft HTML file for offline reading.
        </SheetDescription>
        <form
          onSubmit={(event) => {
            event.preventDefault();
            if (revision === null || cache.isMutating({ mutationKey, exact: true })) return;
            write.mutate({ revision, includePrivateNote });
          }}
        >
          <label className="manual-shelf-checklist-export-note">
            <input
              type="checkbox"
              checked={includePrivateNote}
              disabled={busy}
              onChange={(event) => setIncludePrivateNote(event.currentTarget.checked)}
            />
            Include the current private shelf note
          </label>
          <div className="manual-shelf-checklist-export-actions">
            <Button type="submit" disabled={busy} focusableWhenDisabled>
              {busy ? 'Saving draft…' : 'Choose HTML file'}
            </Button>
            <SheetClose
              render={
                <Button
                  type="button"
                  variant="secondary"
                  aria-label="Close export"
                  disabled={busy}
                  focusableWhenDisabled
                />
              }
            >
              Close export
            </SheetClose>
          </div>
        </form>
        {write.isError && <p role="alert">Couldn’t save the draft. {errorMessage(write.error)}</p>}
        {write.isSuccess && write.data === null && <p role="status">Save canceled.</p>}
        {write.data && (
          <div role="status">
            <p>
              Draft saved for revision {write.data.revision}.
              {write.data.includesPrivateNote && ' The file includes your private shelf note.'}
            </p>
            <p>
              <bdi>{write.data.output}</bdi>
            </p>
            {write.data.directorySyncError && (
              <p>The file is visible. RAbbitDen couldn’t sync its folder.</p>
            )}
          </div>
        )}
      </SheetContent>
    </Sheet>
  );
}
