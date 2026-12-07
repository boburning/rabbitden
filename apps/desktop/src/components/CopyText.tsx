import { Check, Copy } from 'lucide-react';
import { useState } from 'react';

import { Button } from '@/components/ui/button';

export function CopyText({ value, label }: { value: string; label: string }) {
  const [status, setStatus] = useState<'ready' | 'copied' | 'failed'>('ready');
  const copied = status === 'copied';
  async function copy() {
    try {
      await navigator.clipboard.writeText(value);
      setStatus('copied');
    } catch {
      setStatus('failed');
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
      {status === 'failed' && (
        <span className="copy-error" role="status">
          Couldn’t copy the text. Select it and copy it manually.
        </span>
      )}
    </>
  );
}
