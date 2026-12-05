import { Gamepad2 } from 'lucide-react';
import { useState } from 'react';

export function CachedGameIcon({ src }: { src: string | undefined }) {
  const [state, setState] = useState<'waiting' | 'loaded' | 'missing'>('waiting');

  return (
    <span
      className="cached-game-icon"
      aria-hidden="true"
      data-loaded={state === 'loaded' || undefined}
    >
      {state !== 'loaded' && <Gamepad2 size={18} />}
      {src && state !== 'missing' && (
        <img
          src={src}
          alt=""
          width={32}
          height={32}
          loading="lazy"
          decoding="async"
          onLoad={() => setState('loaded')}
          onError={() => setState('missing')}
        />
      )}
    </span>
  );
}
