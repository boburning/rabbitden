import { Input as InputPrimitive } from '@base-ui/react/input';
// Adapted from shadcn/ui base-nova. Source and customization notes: provenance.json.
import type { ComponentProps } from 'react';

import { cn } from '@/lib/utils';

export function Input({ className, type, ...props }: ComponentProps<'input'>) {
  return (
    <InputPrimitive
      type={type}
      data-slot="input"
      className={cn('ui-input', className)}
      {...props}
    />
  );
}
