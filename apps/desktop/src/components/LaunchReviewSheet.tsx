import { useRef, type ComponentProps, type ReactNode } from 'react';

import { Button } from '@/components/ui/button';
import {
  Sheet,
  SheetClose,
  SheetContent,
  SheetDescription,
  SheetTitle,
} from '@/components/ui/sheet';

export function LaunchReviewSheet({
  open,
  title,
  description,
  startLabel,
  startDisabled,
  finalFocus,
  status,
  onDismiss,
  onClosed,
  onStart,
  children,
}: {
  open: boolean;
  title: string;
  description: string;
  startLabel: string;
  startDisabled: boolean;
  finalFocus: ComponentProps<typeof SheetContent>['finalFocus'];
  status?: string | undefined;
  onDismiss: () => void;
  onClosed: () => void;
  onStart: () => void;
  children: ReactNode;
}) {
  const back = useRef<HTMLButtonElement>(null);

  return (
    <Sheet
      open={open}
      onOpenChange={(nextOpen) => {
        if (!nextOpen) onDismiss();
      }}
      onOpenChangeComplete={(nextOpen) => {
        if (!nextOpen) onClosed();
      }}
    >
      <SheetContent
        className="launch-review"
        data-controller-dialog=""
        initialFocus={back}
        finalFocus={finalFocus}
        showCloseButton={false}
      >
        <header>
          <SheetTitle>{title}</SheetTitle>
          <SheetDescription>{description}</SheetDescription>
        </header>
        <div className="launch-review-details">{children}</div>
        <footer>
          {status && <p role="status">{status}</p>}
          <div className="flex flex-wrap gap-2">
            <Button type="button" disabled={startDisabled} focusableWhenDisabled onClick={onStart}>
              {startLabel}
            </Button>
            <SheetClose
              render={<Button ref={back} type="button" variant="secondary" aria-label="Back" />}
            >
              Back
            </SheetClose>
          </div>
        </footer>
      </SheetContent>
    </Sheet>
  );
}
