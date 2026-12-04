import { Check, Copy } from 'lucide-react';
import { useState } from 'react';

import { Button } from '@/components/ui/button';

export function CopyText({ value, label }: { value: string; label: string }) {
  const [copied, setCopied] = useState(false);
  const [error, setError] = useState(false);
  async function copy() {
    try {
      await navigator.clipboard.writeText(value);
      setCopied(true);
      setError(false);
    } catch {
      setError(true);
    }
  }
  return (
    <>
      <Button
        variant="ghost"
        type="button"
        onClick={() => void copy()}
        aria-label={copied ? `${label} copied` : `Copy ${label}`}
        title={copied ? 'Copied' : `Copy ${label}`}
      >
        {copied ? <Check size={16} /> : <Copy size={16} />}
      </Button>
      {error && (
        <span className="copy-error" role="status">
          Couldn’t copy the text. Select it and copy it manually.
        </span>
      )}
    </>
  );
}
