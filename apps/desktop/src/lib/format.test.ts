import { describe, expect, it } from 'vite-plus/test';

import cases from '../../../../crates/rabbitden-core/src/paths/display-cases.json';
import { displayPath } from './format';

describe('displayPath', () => {
  it('matches the shared display cases', () => {
    for (const { path, display } of cases.plain) expect(displayPath(path)).toBe(display);
    for (const path of [...cases.kept, ...cases.unchanged]) expect(displayPath(path)).toBe(path);
  });
});
