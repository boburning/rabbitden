import { ChevronDown } from 'lucide-react';
// Adapted from shadcn/ui base-nova. Source and customization notes: provenance.json.
import type { ComponentProps } from 'react';

import { cn } from '@/lib/utils';

type NativeSelectProps = Omit<ComponentProps<'select'>, 'size'> & { size?: 'sm' | 'default' };

export function NativeSelect({ className, size = 'default', ...props }: NativeSelectProps) {
  return (
    <div
      className={cn('select-field', className)}
      data-slot="native-select-wrapper"
      data-size={size}
    >
      <select data-slot="native-select" data-size={size} {...props} />
      <ChevronDown size={16} aria-hidden="true" data-slot="native-select-icon" />
    </div>
  );
}

export function NativeSelectOption(props: ComponentProps<'option'>) {
  return <option data-slot="native-select-option" {...props} />;
}
