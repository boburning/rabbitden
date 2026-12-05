import { ChevronLeft, ChevronRight } from 'lucide-react';
import { useLayoutEffect, useRef } from 'react';

import { Button } from './ui/button';

export function LibraryPageNavigation({
  prev,
  next,
  first,
  label = 'Library pages',
}: {
  prev: (() => void) | undefined;
  next: (() => void) | undefined;
  first: (() => void) | undefined;
  label?: string;
}) {
  const navigation = useRef<HTMLElement>(null);
  useLayoutEffect(() => {
    const region = navigation.current;
    return () => {
      if (region?.contains(document.activeElement)) region.closest('main')?.focus();
    };
  }, []);
  return (
    <nav ref={navigation} className="library-pagination" aria-label={label}>
      {first && (
        <Button
          type="button"
          variant="secondary"
          size="sm"
          onClick={(event) => {
            if (document.activeElement === event.currentTarget)
              event.currentTarget.closest('main')?.focus();
            first();
          }}
        >
          First page
        </Button>
      )}
      <Button
        type="button"
        variant="secondary"
        size="sm"
        disabled={!prev}
        focusableWhenDisabled
        onClick={prev}
      >
        <ChevronLeft size={16} /> Previous page
      </Button>
      <Button
        type="button"
        variant="secondary"
        size="sm"
        disabled={!next}
        focusableWhenDisabled
        onClick={next}
      >
        Next page <ChevronRight size={16} />
      </Button>
    </nav>
  );
}
