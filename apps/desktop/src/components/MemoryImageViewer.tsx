import { useEffect, useId, useState } from 'react';

import { Button } from './ui/button';
import { Sheet, SheetContent, SheetDescription, SheetTitle } from './ui/sheet';

/** Zoom steps as a share of the image's own pixel size. */
const STEPS = [0.1, 0.25, 0.5, 0.75, 1, 1.5, 2, 3, 4];
/** Keep a zoomed image within a size the WebView can draw. */
const MAX_RENDERED_SIDE = 16_384;
const NEAR = 0.001;

type Size = { width: number; height: number };

type Props = {
  title: string;
  src: string;
  open: boolean;
  onOpenChange: (open: boolean) => void;
};

/** A private, local view of one memory's image. It reads the same address as the opened memory. */
export function MemoryImageViewer({ title, src, open, onOpenChange }: Props) {
  const id = useId();
  // `null` fits the whole image in the window; a number is a share of its own pixel size.
  const [scale, setScale] = useState<number | null>(null);
  const [failedSrc, setFailedSrc] = useState<string | null>(null);
  const [natural, setNatural] = useState<Size | null>(null);
  const [frame, setFrame] = useState<HTMLDivElement | null>(null);
  const [frameSize, setFrameSize] = useState<Size | null>(null);
  const failed = failedSrc === src;

  // Measure the frame, so the fitted scale is known for zooming and announcing.
  useEffect(() => {
    if (!frame) return;
    const measure = () => setFrameSize({ width: frame.clientWidth, height: frame.clientHeight });
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(frame);
    return () => observer.disconnect();
  }, [frame]);

  // A fitted image is never drawn larger than its own size.
  const fitScale =
    natural && frameSize && natural.width > 0 && natural.height > 0
      ? Math.min(1, frameSize.width / natural.width, frameSize.height / natural.height)
      : null;
  const ready = natural !== null && fitScale !== null && !failed;
  const current = scale ?? fitScale ?? 1;
  const allowed = natural
    ? STEPS.filter((step) => Math.max(natural.width, natural.height) * step <= MAX_RENDERED_SIDE)
    : [];
  const larger = allowed.find((step) => step > current + NEAR);
  const smaller = [...allowed].reverse().find((step) => step < current - NEAR);

  function zoomTo(next: number | null | undefined) {
    if (ready && next !== undefined) setScale(next);
  }
  const percent = (value: number) => `${Math.round(value * 100)}%`;

  return (
    <Sheet
      open={open}
      onOpenChange={(next) => {
        if (!next) {
          setScale(null);
          // Opening the viewer again tries the image again.
          setFailedSrc(null);
        }
        onOpenChange(next);
      }}
    >
      <SheetContent
        className="memory-viewer"
        data-controller-dialog=""
        // The viewer has no text fields, so zoom keys work from any control in it.
        onKeyDown={(event) => {
          if (event.ctrlKey || event.metaKey || event.altKey) return;
          if (event.key === '+' || event.key === '=') zoomTo(larger);
          else if (event.key === '-') zoomTo(smaller);
          else if (event.key === '0') zoomTo(null);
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
            disabled={!ready}
            focusableWhenDisabled
            onClick={() => zoomTo(null)}
          >
            Fit to window
          </Button>
          <Button
            type="button"
            variant="secondary"
            disabled={!ready || smaller === undefined}
            focusableWhenDisabled
            onClick={() => zoomTo(smaller)}
          >
            Zoom out
          </Button>
          <Button
            type="button"
            variant="secondary"
            disabled={!ready || larger === undefined}
            focusableWhenDisabled
            onClick={() => zoomTo(larger)}
          >
            Zoom in
          </Button>
          <Button
            type="button"
            variant="secondary"
            disabled={!ready || !allowed.includes(1)}
            focusableWhenDisabled
            onClick={() => zoomTo(1)}
          >
            Actual size
          </Button>
        </div>
        <p id={`${id}-zoom`} role="status" className="memory-meta">
          {failed
            ? 'This image could not be shown. The saved memory is unchanged.'
            : !ready
              ? 'Opening the image…'
              : scale === null
                ? // No percentage here: it changes as the window resizes and would repeat.
                  'Fitted to the window'
                : `Zoom ${percent(scale)}`}
        </p>
        {/* The scroll area takes focus so arrow keys pan a zoomed image. */}
        <div
          ref={setFrame}
          className="memory-viewer-frame"
          data-fit={scale === null || undefined}
          tabIndex={0}
          role="region"
          aria-label="Image"
          aria-describedby={`${id}-zoom`}
        >
          {!failed && (
            <img
              src={src}
              alt={`Saved with the memory “${title}”`}
              decoding="async"
              style={
                scale === null || !natural ? undefined : { width: `${natural.width * scale}px` }
              }
              onLoad={(event) =>
                setNatural({
                  width: event.currentTarget.naturalWidth,
                  height: event.currentTarget.naturalHeight,
                })
              }
              onError={() => setFailedSrc(src)}
            />
          )}
        </div>
      </SheetContent>
    </Sheet>
  );
}
