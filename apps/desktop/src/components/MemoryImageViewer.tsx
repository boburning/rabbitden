import { useId, useRef, useState } from 'react';

import { Button } from './ui/button';
import { Sheet, SheetContent, SheetDescription, SheetTitle } from './ui/sheet';

/** Zoom steps as a share of the image's own pixel size. */
const STEPS = [0.25, 0.5, 0.75, 1, 1.5, 2, 3, 4];

type Props = {
  title: string;
  src: string;
  open: boolean;
  onOpenChange: (open: boolean) => void;
};

/** A private, local view of one memory's image. It reads the same address as the opened memory. */
export function MemoryImageViewer({ title, src, open, onOpenChange }: Props) {
  const id = useId();
  const image = useRef<HTMLImageElement>(null);
  // `null` fits the whole image in the window; a number is a share of its own pixel size.
  const [scale, setScale] = useState<number | null>(null);
  const [failed, setFailed] = useState(false);
  const [naturalWidth, setNaturalWidth] = useState(0);

  /** The scale the image is shown at now, including when it is fitted. */
  function shownScale() {
    if (scale !== null) return scale;
    const shown = image.current?.clientWidth ?? 0;
    return naturalWidth > 0 && shown > 0 ? shown / naturalWidth : 1;
  }
  function zoomIn() {
    const current = shownScale();
    setScale(STEPS.find((step) => step > current + 0.001) ?? STEPS.at(-1)!);
  }
  function zoomOut() {
    const current = shownScale();
    setScale([...STEPS].reverse().find((step) => step < current - 0.001) ?? STEPS[0]!);
  }
  const atLargest = scale === STEPS.at(-1);
  const atSmallest = scale === STEPS[0];

  return (
    <Sheet
      open={open}
      onOpenChange={(next) => {
        if (!next) setScale(null);
        onOpenChange(next);
      }}
    >
      <SheetContent
        className="memory-viewer"
        // The viewer has no text fields, so zoom keys work from any control in it.
        onKeyDown={(event) => {
          if (event.key === '+' || event.key === '=') zoomIn();
          else if (event.key === '-') zoomOut();
          else if (event.key === '0') setScale(null);
          else return;
          event.preventDefault();
        }}
      >
        <SheetTitle>{title}</SheetTitle>
        <SheetDescription>
          A private view of this memory’s image. Zoom with the buttons or the +, − and 0 keys, then
          scroll to move around.
        </SheetDescription>
        <div className="memory-viewer-controls" role="group" aria-label="Zoom">
          <Button
            type="button"
            variant="secondary"
            aria-pressed={scale === null}
            onClick={() => setScale(null)}
          >
            Fit to window
          </Button>
          <Button
            type="button"
            variant="secondary"
            disabled={atSmallest}
            focusableWhenDisabled
            onClick={zoomOut}
          >
            Zoom out
          </Button>
          <Button
            type="button"
            variant="secondary"
            disabled={atLargest}
            focusableWhenDisabled
            onClick={zoomIn}
          >
            Zoom in
          </Button>
          <Button
            type="button"
            variant="secondary"
            aria-pressed={scale === 1}
            onClick={() => setScale(1)}
          >
            Actual size
          </Button>
        </div>
        <p id={`${id}-zoom`} role="status" className="memory-meta">
          {scale === null ? 'Fitted to the window' : `Zoom ${Math.round(scale * 100)}%`}
        </p>
        {/* The scroll area takes focus so arrow keys pan a zoomed image. */}
        <div
          className="memory-viewer-frame"
          data-fit={scale === null || undefined}
          tabIndex={0}
          role="region"
          aria-label="Image"
          aria-describedby={`${id}-zoom`}
        >
          {failed ? (
            <p role="status">This image could not be shown. The saved memory is unchanged.</p>
          ) : (
            <img
              ref={image}
              src={src}
              alt={`Saved with “${title}”`}
              decoding="async"
              style={
                scale === null || naturalWidth === 0
                  ? undefined
                  : { width: `${naturalWidth * scale}px` }
              }
              onLoad={(event) => setNaturalWidth(event.currentTarget.naturalWidth)}
              onError={() => setFailed(true)}
            />
          )}
        </div>
      </SheetContent>
    </Sheet>
  );
}
