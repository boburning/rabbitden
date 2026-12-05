import { useId } from 'react';

import { NativeSelect } from './ui/native-select';

export function AppearanceSettings({
  value,
  save,
  saveFailed,
}: {
  value: string;
  save: (next: string) => void;
  saveFailed: boolean;
}) {
  const id = useId();
  return (
    <details className="appearance-settings">
      <summary>Appearance</summary>
      <label htmlFor={id}>Color scheme</label>
      <NativeSelect
        id={id}
        value={value}
        aria-describedby={saveFailed ? `${id}-message` : undefined}
        onChange={(event) => save(event.currentTarget.value)}
      >
        <option value="system">System</option>
        <option value="light">Light</option>
        <option value="dark">Dark</option>
      </NativeSelect>
      <div id={`${id}-message`} role="status">
        {saveFailed && <p>Could not save the color scheme. Try choosing it again.</p>}
      </div>
    </details>
  );
}
