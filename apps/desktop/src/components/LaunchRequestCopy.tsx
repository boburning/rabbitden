export function LaunchRequestCopy({
  fileName,
  copyId,
  sourceSha256,
  listingGameId,
}: {
  fileName: string;
  copyId: string;
  sourceSha256: string;
  listingGameId?: number;
}) {
  return (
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
            {listingGameId !== undefined && (
              <div>
                <dt>Compatibility listing</dt>
                <dd>Game {listingGameId}</dd>
              </div>
            )}
          </dl>
        </details>
      </dd>
    </div>
  );
}
