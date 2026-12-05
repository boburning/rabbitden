import { useMutation, useQueryClient } from '@tanstack/react-query';

import { Button } from '@/components/ui/button';

import { errorMessage } from '../lib/errors';
import type { ChdParentComparisonClient } from '../lib/library-queries';

const parentMatch = {
  matches_declared_sha1: 'Declared SHA-1 matches the required parent.',
  different_declared_sha1: 'Declared SHA-1 differs from the required parent.',
  candidate_sha1_unrecorded: 'The candidate header has no declared SHA-1.',
  no_parent_required: 'The current CHD header has no parent requirement.',
} as const;

export function ChdParentComparison({
  mutationKey,
  copyId,
  sourceSha256,
  compare,
}: {
  mutationKey: readonly unknown[];
  copyId: string;
  sourceSha256: string;
  compare: ChdParentComparisonClient;
}) {
  const queryClient = useQueryClient();
  const comparison = useMutation({
    mutationKey,
    mutationFn: () => compare(copyId, sourceSha256),
    networkMode: 'always',
    retry: false,
  });
  const result = comparison.data;
  const status = comparison.isPending
    ? 'Comparing the selected CHD…'
    : comparison.error
      ? errorMessage(comparison.error)
      : result
        ? parentMatch[result.parentMatch]
        : null;

  return (
    <div>
      <Button
        variant="secondary"
        size="sm"
        disabled={comparison.isPending}
        focusableWhenDisabled
        onClick={() => {
          if (!queryClient.isMutating({ mutationKey, exact: true })) comparison.mutate();
        }}
      >
        Compare parent CHD
      </Button>
      <div role="status">
        {status && <p className="status-text">{status}</p>}
        {result && (
          <dl className="detail-facts">
            <div>
              <dt>Selected candidate</dt>
              <dd className="path-text">{result.candidateFileName}</dd>
            </div>
            {result.candidateSha1 && (
              <div>
                <dt>Candidate declared SHA-1</dt>
                <dd className="fingerprint">{result.candidateSha1}</dd>
              </div>
            )}
          </dl>
        )}
      </div>
    </div>
  );
}
