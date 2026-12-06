import { useMutation } from '@tanstack/react-query';
import { useState } from 'react';

import { Button } from '@/components/ui/button';

import { errorMessage } from '../lib/errors';
import { folderName } from '../lib/format';
import type { VerifyPreparationReceiptClient } from '../lib/library-queries';

type Result = NonNullable<Awaited<ReturnType<VerifyPreparationReceiptClient>>>;

function describeVerification({ candidate, verification }: Result) {
  const name = folderName(candidate);
  switch (verification.state) {
    case 'verified':
      return `${name} matches the preparation receipt.`;
    case 'output_missing':
      return `${name} is unavailable. Choose its current location and try again.`;
    case 'output_changed':
      return `Couldn’t verify ${name}. Its contents or location may have changed.`;
    case 'engine_changed':
    case 'reader_changed':
      return 'This receipt used a different verification version. Use the recorded version to check it.';
    case 'identity_mismatch':
      return `The RetroAchievements hash for ${name} differs from the recorded hash.`;
    case 'unsupported_cartridge':
      return verification.reason.state === 'archive_rejected' &&
        verification.reason.reason.kind === 'resourceLimit'
        ? 'This check exceeded the current read limit. RADen can verify with a higher limit.'
        : `The current reader could not verify ${name}.`;
  }
}

export function VerifyPreparationReceipt({ verify }: { verify: VerifyPreparationReceiptClient }) {
  const [message, setMessage] = useState<string | null>(null);
  const verification = useMutation({
    mutationFn: verify,
    onSuccess: (result) => {
      if (result) setMessage(describeVerification(result));
    },
    onError: (error) => setMessage(errorMessage(error)),
    networkMode: 'always',
    retry: false,
  });

  return (
    <div className="receipt-verification">
      <Button
        type="button"
        variant="secondary"
        disabled={verification.isPending}
        focusableWhenDisabled
        onClick={() => verification.mutate()}
      >
        {verification.isPending ? 'Checking preparation receipt…' : 'Verify preparation receipt'}
      </Button>
      <div role="status">{message && <p>{message}</p>}</div>
    </div>
  );
}
