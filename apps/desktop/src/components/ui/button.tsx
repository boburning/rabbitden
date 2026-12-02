// Adapted from shadcn/ui base-nova. Source and customization notes: provenance.json.
import type { ComponentProps } from 'react';
import { Button as ButtonPrimitive } from '@base-ui/react/button';
import { cva } from 'class-variance-authority';
import type { VariantProps } from 'class-variance-authority';
import { cn } from '@/lib/utils';

const buttonVariants = cva('', {
  variants: {
    variant: {
      default: 'button primary',
      outline: 'button secondary',
      secondary: 'button secondary',
      ghost: 'icon-button',
      link: 'text-button',
      unstyled: '',
    },
    size: { default: '', sm: 'small', icon: 'icon-button' },
  },
  defaultVariants: { variant: 'default', size: 'default' },
});

type ButtonProps = Omit<ComponentProps<typeof ButtonPrimitive>, 'className'> &
  VariantProps<typeof buttonVariants> & { className?: string };

function Button({ className, variant = 'default', size = 'default', ...props }: ButtonProps) {
  return (
    <ButtonPrimitive
      data-slot="button"
      type="button"
      className={cn(buttonVariants({ variant, size, className }))}
      {...props}
    />
  );
}

export { Button, buttonVariants };
