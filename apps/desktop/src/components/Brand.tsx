export function RabbitMark({ className = '' }: { className?: string }) {
  return (
    <svg className={className} viewBox="0 0 48 48" fill="none" aria-hidden="true">
      <path
        d="M16 23c-3-5-5-14-1-15 4-1 6 9 6 13m6 0c0-4 2-14 6-13 4 1 2 10-1 15m-16 0c-4 2-6 5-6 9 0 7 7 10 14 10s14-3 14-10c0-4-2-7-6-9"
        stroke="currentColor"
        strokeWidth="2.3"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
      <path
        d="M18 30h.01M30 30h.01M22 35l2 2 2-2"
        stroke="currentColor"
        strokeWidth="2.8"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}

export function Brand() {
  return (
    <div className="brand">
      <RabbitMark className="brand-mark" />
      <span>
        <strong>
          <span className="brand-ra">RA</span>bbitDen
        </strong>
        <span className="brand-subtitle">A home for your games</span>
      </span>
    </div>
  );
}
