import { displayPath, formatDate } from '../lib/format';
import type { RetroArchSetupClient } from '../lib/library-queries';
import { LaunchRequestCopy } from './LaunchRequestCopy';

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
    case 'tracked_casual':
      return 'Tracked Casual play without saves';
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
      <LaunchRequestCopy
        fileName={fileName}
        copyId={copyId}
        sourceSha256={sourceSha256}
        listingGameId={pageGameId}
      />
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
