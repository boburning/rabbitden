import { useId } from 'react';

import { NativeSelect } from './ui/native-select';

type AppearanceFlag = {
  enabled: boolean;
  save: (next: boolean) => void;
  saveFailed: boolean;
};

function AppearanceToggle({
  setting,
  label,
  help,
  error,
}: {
  setting: AppearanceFlag;
  label: string;
  help: string;
  error: string;
}) {
  const id = useId();
  return (
    <>
      <label className="appearance-toggle">
        <input
          type="checkbox"
          checked={setting.enabled}
          aria-describedby={setting.saveFailed ? `${id}-help ${id}-message` : `${id}-help`}
          onChange={(event) => setting.save(event.currentTarget.checked)}
        />
        {label}
      </label>
      <div className="appearance-toggle-help" id={`${id}-help`}>
        {help}
      </div>
      <div id={`${id}-message`} role="status">
        {setting.saveFailed && <p>{error}</p>}
      </div>
    </>
  );
}

export function AppearanceSettings({
  colorScheme,
  reduceMotion,
  increaseContrast,
  largerText,
  compactFileRows,
}: {
  colorScheme: { value: string; save: (next: string) => void; saveFailed: boolean };
  reduceMotion: AppearanceFlag;
  increaseContrast: AppearanceFlag;
  largerText: AppearanceFlag;
  compactFileRows?: AppearanceFlag;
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
      <AppearanceToggle
        setting={largerText}
        label="Larger text"
        help="Increases text size throughout RAbbitDen."
        error="Could not save the text size. Try again."
      />
      {compactFileRows && (
        <AppearanceToggle
          setting={compactFileRows}
          label="Compact file rows"
          help="Shows more scanned files at once in Library."
          error="Could not save the file row spacing. Try again."
        />
      )}
      <AppearanceToggle
        setting={reduceMotion}
        label="Reduce motion"
        help="Your system can also reduce motion."
        error="Could not save the motion preference. Try again."
      />
      <AppearanceToggle
        setting={increaseContrast}
        label="Increase contrast"
        help="Strengthens text and control outlines. Your system can also increase contrast."
        error="Could not save the contrast preference. Try again."
      />
    </details>
  );
}
