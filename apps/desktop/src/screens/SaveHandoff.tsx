import { useIsMutating, useMutation, useQueryClient } from '@tanstack/react-query';
import { useEffect, useId, useRef, useState } from 'react';

import { Button } from '@/components/ui/button';

import type { ApplicationClient } from '../lib/application-client';
import { ApplicationError, errorMessage } from '../lib/errors';
import { displayPath, folderName, formatBytes } from '../lib/format';

type SaveHandoffClient = NonNullable<ApplicationClient['saveHandoff']>;
type InputKind = 'receipt' | 'save';

export function SaveHandoff({ client }: { client: SaveHandoffClient }) {
  const heading = useId();
  const queryClient = useQueryClient();
  const mutationKey = ['save-handoff', heading] as const;
  const busy = useIsMutating({ mutationKey }) > 0;
  const [receipt, setReceipt] = useState<string | null>(null);
  const [source, setSource] = useState<string | null>(null);
  const reviewOrigin = useRef<Element | null>(null);
  const receiptOrigin = useRef<Element | null>(null);
  const reviewFeedback = useRef<HTMLParagraphElement>(null);
  const receiptFeedback = useRef<HTMLParagraphElement>(null);

  const verification = useMutation({
    mutationKey,
    mutationFn: ([receipt, source]: [string, string]) => client.verify(receipt, source),
    networkMode: 'always',
    retry: false,
  });
  const keep = useMutation({
    mutationKey,
    mutationFn: (request: Parameters<SaveHandoffClient['keepCopy']>) => client.keepCopy(...request),
    networkMode: 'always',
    retry: false,
  });
  const choose = useMutation({
    mutationKey,
    mutationFn: (kind: InputKind) =>
      kind === 'receipt' ? client.selectReceipt() : client.selectSave(),
    onSuccess: (path, kind) => {
      if (!path) return;
      if (kind === 'receipt') setReceipt(path);
      else setSource(path);
      verification.reset();
      keep.reset();
    },
    networkMode: 'always',
    retry: false,
  });

  const failure = choose.error ?? keep.error ?? verification.error;
  const copyRefused =
    keep.error instanceof ApplicationError && keep.error.code === 'invalid_save_snapshot';
  const review = verification.data;
  const available = () => queryClient.isMutating({ mutationKey }) === 0;

  useEffect(() => {
    if (review && document.activeElement === reviewOrigin.current) {
      reviewOrigin.current = null;
      reviewFeedback.current?.focus();
    }
  }, [review]);

  useEffect(() => {
    if (keep.data && document.activeElement === receiptOrigin.current) {
      receiptOrigin.current = null;
      receiptFeedback.current?.focus();
    }
  }, [keep.data]);

  return (
    <section className="recovery-section" aria-labelledby={heading}>
      <div className="recovery-section-heading">
        <div>
          <h2 id={heading}>Receive a cartridge save</h2>
          <p>Verify a received save against its receipt before keeping a separate copy.</p>
        </div>
      </div>
      <div className="recovery-fields">
        <div className="recovery-field">
          <Button
            type="button"
            variant="secondary"
            aria-describedby={receipt ? `${heading}-receipt` : undefined}
            disabled={busy}
            focusableWhenDisabled
            onClick={() => {
              if (available()) choose.mutate('receipt');
            }}
          >
            Choose save receipt
          </Button>
          {receipt && <code id={`${heading}-receipt`}>{folderName(receipt)}</code>}
        </div>
        <div className="recovery-field">
          <Button
            type="button"
            variant="secondary"
            aria-describedby={source ? `${heading}-source` : undefined}
            disabled={busy}
            focusableWhenDisabled
            onClick={() => {
              if (available()) choose.mutate('save');
            }}
          >
            Choose received save
          </Button>
          {source && <code id={`${heading}-source`}>{folderName(source)}</code>}
        </div>
      </div>
      <div className="workspace-recovery-actions">
        <Button
          type="button"
          disabled={busy || !receipt || !source}
          focusableWhenDisabled
          onClick={() => {
            if (!receipt || !source || !available()) return;
            choose.reset();
            keep.reset();
            reviewOrigin.current = document.activeElement;
            verification.mutate([receipt, source]);
          }}
        >
          {verification.isPending ? 'Verifying save…' : 'Verify received save'}
        </Button>
      </div>
      <div className="recovery-feedback" role="status">
        {failure ? (
          <p className="recovery-error">
            {failure instanceof ApplicationError && failure.code === 'backup_destination_in_use'
              ? 'Choose a new file. The selected destination is in use.'
              : errorMessage(failure)}
          </p>
        ) : null}
        {!copyRefused && review && (
          <p ref={reviewFeedback} tabIndex={-1}>
            {review.bytesMatch
              ? `The save matches the receipt byte for byte (${formatBytes(review.sizeBytes)}).`
              : 'The save differs from the receipt. Choose the matching files and verify again.'}
          </p>
        )}
      </div>
      <div className="workspace-recovery-actions">
        <Button
          type="button"
          variant="secondary"
          disabled={busy || !review?.bytesMatch || copyRefused}
          focusableWhenDisabled
          onClick={() => {
            if (!receipt || !source || !review?.bytesMatch || copyRefused || !available()) return;
            choose.reset();
            receiptOrigin.current = document.activeElement;
            keep.mutate([receipt, source, review]);
          }}
        >
          {keep.isPending ? 'Keeping save copy…' : 'Keep a separate save copy'}
        </Button>
      </div>
      <div className="recovery-feedback" role="status">
        {keep.data && (
          <p ref={receiptFeedback} tabIndex={-1}>
            Kept a verified copy at <code>{displayPath(keep.data.output)}</code>.
            {keep.data.directorySyncError && ' Could not confirm the folder update.'}
          </p>
        )}
      </div>
    </section>
  );
}
