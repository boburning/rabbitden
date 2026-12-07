import { displayPath, formatDate } from '../lib/format';
import type { RetroArchSetupClient } from '../lib/library-queries';

type PlayCommand = Parameters<RetroArchSetupClient['play']>[0];

function saveChoice(session: PlayCommand['session'] | undefined, inputSnapshotId: string | null) {
  switch (session) {
    case 'record_checkpoint':
      return inputSnapshotId
        ? 'Load the checkpoint and keep a new one'
        : 'Start fresh and keep a checkpoint';
    case 'record_local_save':
      return inputSnapshotId
        ? 'Load the cartridge save and keep a new one'
        : 'Start fresh and keep a cartridge save';
    case 'temporary_play':
      return 'Start fresh with temporary saves';
    case 'headless_probe':
    case undefined:
      return 'Unavailable';
  }
}

export function RetroArchRequestDetails({
  fileName,
  copyId,
  sourceSha256,
  pageGameId,
  session,
  inputSnapshotId,
  savedStartAt,
  setup,
}: {
  fileName: string;
  copyId: string;
  sourceSha256: string;
  pageGameId: number;
  session: PlayCommand['session'] | undefined;
  inputSnapshotId: string | null;
  savedStartAt: string | null;
  setup: PlayCommand['reviewedSetup'] | undefined;
}) {
  return (
    <dl className="detail-facts">
      <div>
        <dt>Copy</dt>
        <dd>
          <bdi>{fileName}</bdi>
          <details className="session-copy-details">
            <summary>Copy details</summary>
            <dl className="detail-facts">
              <div>
                <dt>Copy ID</dt>
                <dd className="fingerprint">{copyId}</dd>
              </div>
              <div>
                <dt>File fingerprint (SHA-256)</dt>
                <dd className="fingerprint">{sourceSha256}</dd>
              </div>
              <div>
                <dt>Compatibility listing</dt>
                <dd>Game {pageGameId}</dd>
              </div>
            </dl>
          </details>
        </dd>
      </div>
      <div>
        <dt>Save choice</dt>
        <dd>
          {saveChoice(session, inputSnapshotId)}
          {savedStartAt && (
            <time className="block" dateTime={savedStartAt}>
              Saved {formatDate(savedStartAt)}
            </time>
          )}
          {inputSnapshotId && (
            <details>
              <summary>Selected save ID</summary>
              <bdi className="fingerprint">{inputSnapshotId}</bdi>
            </details>
          )}
        </dd>
      </div>
      <div>
        <dt>Emulator</dt>
        <dd>RetroArch</dd>
      </div>
      {setup && (
        <>
          <div>
            <dt>Executable</dt>
            <dd className="fingerprint">
              <bdi>{displayPath(setup.executable)}</bdi>
            </dd>
          </div>
          <div>
            <dt>Core</dt>
            <dd className="fingerprint">
              <bdi>{displayPath(setup.core)}</bdi>
            </dd>
          </div>
        </>
      )}
      <div>
        <dt>RetroAchievements mode</dt>
        <dd>Tracking off</dd>
      </div>
      <div>
        <dt>Achievement sets</dt>
        <dd>None requested</dd>
      </div>
      <div>
        <dt>Emulator account</dt>
        <dd>None used</dd>
      </div>
    </dl>
  );
}
