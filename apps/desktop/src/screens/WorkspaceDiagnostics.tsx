import { useIsMutating, useMutation, useQueryClient } from '@tanstack/react-query';
import { useEffect, useId, useRef, useState } from 'react';

import { Button } from '@/components/ui/button';

import type { ApplicationClient } from '../lib/application-client';
import { ApplicationError, errorMessage } from '../lib/errors';
import { displayPath } from '../lib/format';

type DiagnosticsClient = NonNullable<ApplicationClient['diagnostics']>;
type Selection = Parameters<DiagnosticsClient['preview']>[0];

const reportGroups = [
  ['runtime', 'Build and platform'],
  ['inventory', 'Library counts'],
  ['scanJobs', 'Scan job counts'],
] as const satisfies ReadonlyArray<readonly [keyof Selection, string]>;

export function WorkspaceDiagnostics({
  client,
  clientId,
}: {
  client: DiagnosticsClient;
  clientId: string;
}) {
  const heading = useId();
  const contents = useId();
  const reviewButton = useRef<HTMLButtonElement>(null);
  const previewHeading = useRef<HTMLHeadingElement>(null);
  const saveButton = useRef<HTMLButtonElement>(null);
  const receipt = useRef<HTMLParagraphElement>(null);
  const [selection, setSelection] = useState<Selection>({
    runtime: true,
    inventory: false,
    scanJobs: false,
  });
  const queryClient = useQueryClient();
  const mutationKey = ['workspace-diagnostics', clientId] as const;
  const currentReport = { mutationKey, exact: true };
  const busy = useIsMutating(currentReport) > 0;
  const review = useMutation({
    mutationKey,
    mutationFn: client.preview,
    networkMode: 'always',
    retry: false,
  });
  const save = useMutation({
    mutationKey,
    mutationFn: ({ selection, fingerprint }: { selection: Selection; fingerprint: string }) =>
      client.save(selection, fingerprint),
    onError: (error) => {
      if (
        error instanceof ApplicationError &&
        error.code === 'diagnostic_preview_changed' &&
        saveButton.current === document.activeElement
      ) {
        reviewButton.current?.focus();
      }
    },
    networkMode: 'always',
    retry: false,
  });
  const reportChanged =
    save.error instanceof ApplicationError && save.error.code === 'diagnostic_preview_changed';
  const preview = reportChanged ? null : review.data;
  const hasSelection = reportGroups.some(([group]) => selection[group]);
  const error = review.error ?? save.error;

  useEffect(() => {
    if (preview && reviewButton.current === document.activeElement) {
      previewHeading.current?.focus();
    }
  }, [preview]);

  useEffect(() => {
    if (save.data && saveButton.current === document.activeElement) {
      receipt.current?.focus();
    }
  }, [save.data]);

  return (
    <section className="recovery-section" aria-labelledby={heading}>
      <div className="recovery-section-heading">
        <div>
          <h2 id={heading}>Diagnostic report</h2>
          <p>Review build information and counts before saving a report to share.</p>
        </div>
      </div>
      <fieldset className="diagnostic-groups" disabled={busy}>
        <legend>Include in report</legend>
        {reportGroups.map(([group, label]) => (
          <label key={group}>
            <input
              type="checkbox"
              checked={selection[group]}
              onChange={(event) => {
                setSelection({ ...selection, [group]: event.currentTarget.checked });
                review.reset();
                save.reset();
              }}
            />
            {label}
          </label>
        ))}
      </fieldset>
      <div className="workspace-recovery-actions">
        <Button
          ref={reviewButton}
          variant="secondary"
          disabled={!hasSelection || busy}
          focusableWhenDisabled
          onClick={() => {
            if (queryClient.isMutating(currentReport)) return;
            save.reset();
            review.mutate(selection);
          }}
        >
          Review diagnostic report
        </Button>
      </div>
      {preview && (
        <div className="diagnostic-preview" key={preview.fingerprint}>
          <h3 ref={previewHeading} id={contents} tabIndex={-1}>
            Report contents
          </h3>
          <pre tabIndex={0} role="region" aria-labelledby={contents}>
            {preview.contents}
          </pre>
          <div className="workspace-recovery-actions">
            <Button
              ref={saveButton}
              disabled={busy}
              focusableWhenDisabled
              onClick={() => {
                if (!queryClient.isMutating(currentReport)) {
                  save.mutate({ selection, fingerprint: preview.fingerprint });
                }
              }}
            >
              Save diagnostic report…
            </Button>
          </div>
        </div>
      )}
      <div className="recovery-feedback" role="status">
        {review.isPending && <p>Preparing the report…</p>}
        {save.isPending && <p>Saving the report…</p>}
        {error && <p className="recovery-error">{errorMessage(error)}</p>}
        {review.isSuccess && !review.data && (
          <p>Diagnostic reports are unavailable on this device.</p>
        )}
        {save.data && (
          <p ref={receipt} tabIndex={-1}>
            Report saved to <code>{displayPath(save.data)}</code>.
          </p>
        )}
      </div>
    </section>
  );
}
