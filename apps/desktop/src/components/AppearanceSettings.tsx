import { useId } from 'react';

import { NativeSelect } from './ui/native-select';

export function AppearanceSettings({
  colorScheme,
  reduceMotion,
}: {
  colorScheme: { value: string; save: (next: string) => void; saveFailed: boolean };
  reduceMotion: { enabled: boolean; save: (next: boolean) => void; saveFailed: boolean };
}) {
  const id = useId();
  return (
    <details className="appearance-settings">
      <summary>Appearance</summary>
      <label htmlFor={id}>Color scheme</label>
      <NativeSelect
        id={id}
        value={colorScheme.value}
        aria-describedby={colorScheme.saveFailed ? `${id}-message` : undefined}
        onChange={(event) => colorScheme.save(event.currentTarget.value)}
      >
        <option value="system">System</option>
        <option value="light">Light</option>
        <option value="dark">Dark</option>
      </NativeSelect>
      <div id={`${id}-message`} role="status">
        {colorScheme.saveFailed && <p>Could not save the color scheme. Try choosing it again.</p>}
      </div>
      <label className="reduce-motion-setting">
        <input
          type="checkbox"
          checked={reduceMotion.enabled}
          aria-describedby={
            reduceMotion.saveFailed ? `${id}-motion-help ${id}-motion-message` : `${id}-motion-help`
          }
          onChange={(event) => reduceMotion.save(event.currentTarget.checked)}
        />
        Reduce motion
      </label>
      <div className="motion-setting-help" id={`${id}-motion-help`}>
        Your system can also reduce motion.
      </div>
      <div id={`${id}-motion-message`} role="status">
        {reduceMotion.saveFailed && <p>Could not save the motion preference. Try again.</p>}
      </div>
    </details>
  );
}
