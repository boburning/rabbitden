import { useIsMutating, useMutation, useQueryClient } from '@tanstack/react-query';
import { useEffect, useId, useRef, useState, type ReactNode } from 'react';

import { Button } from '@/components/ui/button';

import { ApplicationError, errorMessage } from '../lib/errors';
import { displayPath, folderName, formatBytes } from '../lib/format';
import type {
  CartridgeSaveHandoffClient,
  WorkspaceSaveHandoffClient,
} from '../lib/library-queries';

type InputKind = 'receipt' | 'save';

export function SaveHandoff({ client }: { client: WorkspaceSaveHandoffClient }) {
  const heading = useId();
  return (
    <section className="recovery-section" aria-labelledby={heading}>
      <div className="recovery-section-heading">
        <div>
          <h2 id={heading}>Receive a cartridge save</h2>
          <p>Verify a received save against its receipt before keeping a separate copy.</p>
        </div>
      </div>
      <SaveHandoffForm
        client={client}
        reviewLabel="Verify received save"
        keepLabel="Keep a separate save copy"
        review={client.verify}
        keep={client.keepCopy}
        canKeep={(review) => review.bytesMatch}
        invalidReview={(error) =>
          error instanceof ApplicationError && error.code === 'invalid_save_snapshot'
        }
        reviewText={(review) =>
          review.bytesMatch
            ? `The save matches the receipt byte for byte (${formatBytes(review.sizeBytes)}).`
            : 'The save differs from the receipt. Choose the matching files and verify again.'
        }
        keptText={(kept) => (
          <>
            Kept a verified copy at <code>{displayPath(kept.output)}</code>.
            {kept.directorySyncError && ' Could not confirm the folder update.'}
          </>
        )}
      />
    </section>
  );
}

export function ReceiveCartridgeSave({
  client,
  scope,
  fileName,
  mutationKey,
  disabled,
  onKept,
}: {
  client: CartridgeSaveHandoffClient;
  scope: Parameters<CartridgeSaveHandoffClient['review']>[0];
  fileName: string;
  mutationKey: readonly unknown[];
  disabled: boolean;
  onKept: () => Promise<void>;
}) {
  return (
    <details className="ra-session-receipt">
      <summary>Receive a cartridge save</summary>
      <p>Choose a save and its RAbbitDen receipt from a source you trust.</p>
      <SaveHandoffForm
        client={client}
        mutationKey={mutationKey}
        disabled={disabled}
        reviewLabel="Review save for this copy"
        keepLabel="Keep in Save history"
        review={(receipt, save) => client.review(scope, receipt, save)}
        keep={async (receipt, save, reviewed) => {
          const kept = await client.keep(scope, receipt, save, reviewed);
          if (kept) await onKept();
          return kept;
        }}
        canKeep={() => true}
        invalidReview={() => true}
        reviewText={(review) => (
          <>
            This {formatBytes(review.sizeBytes)} save matches <strong>{fileName}</strong> and
            RetroArch {review.retroarchVersion}. Keeping it adds a separate entry to Save history.
          </>
        )}
        keptText={() => (
          <>
            Kept the received save in Save history. To play, turn on{' '}
            <strong>Keep a new cartridge save</strong>, then choose the received save.
          </>
        )}
      />
    </details>
  );
}

function SaveHandoffForm<Review, Kept>({
  client,
  mutationKey,
  disabled = false,
  reviewLabel,
  keepLabel,
  review: verify,
  keep: keepCopy,
  canKeep,
  invalidReview,
  reviewText,
  keptText,
}: {
  client: Pick<WorkspaceSaveHandoffClient, 'selectReceipt' | 'selectSave'>;
  mutationKey?: readonly unknown[];
  disabled?: boolean;
  reviewLabel: string;
  keepLabel: string;
  review: (receipt: string, save: string) => Promise<Review | null>;
  keep: (receipt: string, save: string, reviewed: Review) => Promise<Kept | null>;
  canKeep: (review: Review) => boolean;
  invalidReview: (error: Error) => boolean;
  reviewText: (review: Review) => ReactNode;
  keptText: (kept: Kept) => ReactNode;
}) {
  const heading = useId();
  const queryClient = useQueryClient();
  const operationKey = mutationKey ?? ['save-handoff', heading];
  const working = useIsMutating({ mutationKey: operationKey }) > 0;
  const busy = disabled || working;
  const [receipt, setReceipt] = useState<string | null>(null);
  const [source, setSource] = useState<string | null>(null);
  const reviewOrigin = useRef<Element | null>(null);
  const receiptOrigin = useRef<Element | null>(null);
  const reviewFeedback = useRef<HTMLParagraphElement>(null);
  const receiptFeedback = useRef<HTMLParagraphElement>(null);

  const verification = useMutation({
    mutationKey: operationKey,
    mutationFn: ([receipt, source]: [string, string]) => verify(receipt, source),
    networkMode: 'always',
    retry: false,
  });
  const keep = useMutation({
    mutationKey: operationKey,
    mutationFn: (request: [string, string, Review]) => keepCopy(...request),
    networkMode: 'always',
    retry: false,
  });
  const choose = useMutation({
    mutationKey: operationKey,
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
  const copyRefused = keep.error !== null && invalidReview(keep.error);
  const review = verification.data;
  const available = () => !disabled && queryClient.isMutating({ mutationKey: operationKey }) === 0;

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
    <>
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
          {verification.isPending ? 'Verifying save…' : reviewLabel}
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
            {reviewText(review)}
          </p>
        )}
        {verification.isSuccess && !review && <p>Save review is unavailable on this device.</p>}
      </div>
      <div className="workspace-recovery-actions">
        <Button
          type="button"
          variant="secondary"
          disabled={busy || !review || !canKeep(review) || copyRefused}
          focusableWhenDisabled
          onClick={() => {
            if (!receipt || !source || !review || !canKeep(review) || copyRefused || !available())
              return;
            choose.reset();
            receiptOrigin.current = document.activeElement;
            keep.mutate([receipt, source, review]);
          }}
        >
          {keep.isPending ? 'Keeping save copy…' : keepLabel}
        </Button>
      </div>
      <div className="recovery-feedback" role="status">
        {keep.data && (
          <p ref={receiptFeedback} tabIndex={-1}>
            {keptText(keep.data)}
          </p>
        )}
      </div>
    </>
  );
}
