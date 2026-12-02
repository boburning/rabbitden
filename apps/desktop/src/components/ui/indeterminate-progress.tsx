/** Native indeterminate semantics without inventing percentage progress. */
export function IndeterminateProgress({ label }: { label: string }) {
  return <progress className="loading-spinner" aria-label={label} />;
}
