import { ChevronDown } from 'lucide-react';
// Adapted from shadcn/ui base-nova. Source and customization notes: provenance.json.
import type { ComponentProps } from 'react';

import { cn } from '@/lib/utils';

export function NativeSelect({ className, ...props }: ComponentProps<'select'>) {
  return (
    <div className={cn('select-field', className)} data-slot="native-select-wrapper">
      <select data-slot="native-select" {...props} />
      <ChevronDown size={16} aria-hidden="true" data-slot="native-select-icon" />
    </div>
  );
}
