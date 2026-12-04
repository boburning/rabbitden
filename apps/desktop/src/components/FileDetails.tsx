import type { LibraryEntry } from '@rabbitden/contracts';
import { Check, Copy, File, Info, X } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';

import { Button } from '@/components/ui/button';

import { useApplication } from '../lib/application-context';
import { formatBytes, formatDate } from '../lib/format';
import { RetroAchievementsCheck } from './RetroAchievementsCheck';

function CopyText({ value, label }: { value: string; label: string }) {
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

export function FileDetails({
  entry,
  sample,
  onClose,
}: {
  entry: LibraryEntry;
  sample: boolean;
  onClose: () => void;
}) {
  const { client } = useApplication();
  const panel = useRef<HTMLElement>(null);
  useEffect(() => {
    if (window.matchMedia('(max-width: 990px)').matches) {
      panel.current?.scrollIntoView({ block: 'start' });
      panel.current?.focus({ preventScroll: true });
    }
  }, [entry.id]);
  return (
    <aside ref={panel} className="file-details" aria-label="Selected file details" tabIndex={-1}>
      <div className="detail-heading">
        <h2>File details</h2>
        <Button variant="ghost" type="button" onClick={onClose} aria-label="Close file details">
          <X size={18} />
        </Button>
      </div>
      <div className="detail-file-icon">
        <File size={34} strokeWidth={1.4} />
        <span>{entry.extension?.toUpperCase() || 'FILE'}</span>
      </div>
      <h3 className="detail-name">{entry.fileName}</h3>
      <p className={`availability ${entry.availability === 'missing' ? 'is-missing' : ''}`}>
        <span className="status-dot" />
        {entry.availability === 'missing' ? 'Missing from folder' : 'Present at last scan'}
      </p>
      {sample && <p className="sample-note">Synthetic sample · no file on your device</p>}
      <section className="detail-section compatibility-detail">
        <div className="section-title">
          <h4>RetroAchievements</h4>
          <Info size={16} />
        </div>
        {client.retroAchievements ? (
          <RetroAchievementsCheck
            clientId={client.id}
            service={client.retroAchievements}
            copyId={entry.id}
            sha256={entry.sha256}
            available={entry.availability === 'present'}
          />
        ) : (
          <>
            <p className="status-text">Compatibility not checked</p>
            <p>Open the desktop app to check local files.</p>
          </>
        )}
      </section>
      <section className="detail-section">
        <div className="section-title">
          <h4>Location</h4>
          <CopyText value={entry.path} label="file path" />
        </div>
        <p className="path-text">{entry.path}</p>
        <dl className="detail-facts">
          <div>
            <dt>Size</dt>
            <dd>{formatBytes(entry.sizeBytes)}</dd>
          </div>
          <div>
            <dt>Last inventoried</dt>
            <dd>{formatDate(entry.scannedAt)}</dd>
          </div>
        </dl>
      </section>
      <section className="detail-section">
        <div className="section-title">
          <h4>File fingerprint</h4>
          <CopyText value={entry.sha256} label="SHA-256 fingerprint" />
        </div>
        <code className="fingerprint">{entry.sha256}</code>
        <p className="fingerprint-explanation">
          SHA-256 identifies this file’s bytes. It is separate from a RetroAchievements game hash.
          {sample ? ' This example value is synthetic.' : ''}
        </p>
      </section>
    </aside>
  );
}
