import { CopyText } from './CopyText';

export function RetroArchRecoveryFiles({
  paths,
  recentPath,
  truncated,
  failed,
}: {
  paths: string[];
  recentPath: string | null;
  truncated: boolean;
  failed: boolean;
}) {
  const available = recentPath && !paths.includes(recentPath) ? [recentPath, ...paths] : paths;
  if (!available.length && !truncated && !failed) return null;

  return (
    <details className="ra-session-receipt">
      <summary>Save recovery files</summary>
      {available.length > 0 && (
        <ul className="ra-recovery-files">
          {available.map((path) => (
            <li key={path}>
              <div className="ra-recovery-path">
                <span className="path-text">{path}</span>
                <CopyText value={path} label="recovery file path" />
              </div>
            </li>
          ))}
        </ul>
      )}
      {failed && (
        <p role="status">
          Couldn’t read all save recovery files. Open File details again to retry.
        </p>
      )}
      {truncated && <p>More recovery files may be available in the channel cache.</p>}
    </details>
  );
}
