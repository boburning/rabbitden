import type { RaIdentity, RaOfficialAwardKind, RaSetKind } from '@rabbitden/contracts';
import type { RaChecklistReference, RaSavedSetProgressGap } from '@rabbitden/contracts/native';

export const raSetKindLabels = {
  base: 'Base',
  bonus: 'Bonus',
  challenge: 'Challenge',
  specialty: 'Specialty',
  exclusive: 'Exclusive',
  planned_bonus: 'Planned Bonus',
  planned_challenge: 'Planned Challenge',
  planned_specialty: 'Planned Specialty',
} satisfies Record<RaSetKind, string>;

export const awardLabels = {
  beaten_casual: 'Beaten (Casual)',
  beaten_hardcore: 'Beaten (Hardcore)',
  completed: 'Completed',
  mastered: 'Mastered',
} satisfies Record<RaOfficialAwardKind, string>;

export const savedSetProgressGapLabels = {
  published_membership_unavailable: 'The saved published achievement list is unavailable.',
  backing_game_unavailable: 'The saved set does not verify its backing game.',
  progress_details_unavailable:
    'Saved achievement details are unavailable for this set and profile.',
  published_membership_mismatch: 'The saved account and set captures list different achievements.',
  published_catalog_mismatch: 'The catalog and saved set capture give different published totals.',
  unlock_counts_mismatch: 'Saved unlock dates and totals disagree.',
} satisfies Record<RaSavedSetProgressGap, string>;

export const finishGoalLabels = { beat: 'Beat', complete: 'Complete', master: 'Master' };
export const playModeLabels = { casual: 'Casual', hardcore: 'Hardcore' };

export function formatChecklistReference(reference: RaChecklistReference): string {
  switch (reference.kind) {
    case 'game':
      return `Game ${reference.gameId}`;
    case 'game_set':
      return `Game ${reference.gameId} · Set ${reference.setId}`;
    case 'achievement':
      return `Achievement ${reference.achievementId}`;
  }
}

export function folderName(path: string): string {
  return (
    path
      .replace(/[\\/]+$/, '')
      .split(/[\\/]/)
      .pop() || path
  );
}

// Windows canonical paths use the verbatim `\\?\` form. Show and copy the
// plain form only when it names the same file; otherwise keep the original.
// RADen applies the same rules through `rabbitden_core::display_path`. Both
// test suites check the shared cases in
// `crates/rabbitden-core/src/paths/display-cases.json`.
const MAX_PLAIN_PATH = 260;
const reservedNames = new Set([
  'CON',
  'PRN',
  'AUX',
  'NUL',
  ...Array.from({ length: 9 }, (_, index) => `COM${index + 1}`),
  ...Array.from({ length: 9 }, (_, index) => `LPT${index + 1}`),
  // Windows also reserves these device names, including superscript digits.
  'COM0',
  'LPT0',
  'COM\u00b9',
  'COM\u00b2',
  'COM\u00b3',
  'LPT\u00b9',
  'LPT\u00b2',
  'LPT\u00b3',
  'CONIN$',
  'CONOUT$',
]);

// Every character Windows rejects in a file name is ASCII, so UTF-16 code units suffice.
function hasReservedCharacter(name: string) {
  for (let index = 0; index < name.length; index++) {
    const code = name.charCodeAt(index);
    if (code < 32 || '<>:"/|?*'.includes(name[index]!)) return true;
  }
  return false;
}

function plainComponent(name: string) {
  return (
    name.length > 0 &&
    name.length <= 255 &&
    name !== '.' &&
    name !== '..' &&
    !hasReservedCharacter(name) &&
    !/[. ]$/.test(name) &&
    // Trim every character either implementation treats as trailing space,
    // so a doubtful device name keeps its verbatim form.
    !reservedNames.has(
      name
        .split('.')[0]!
        .replace(/[\s\u0085]+$/u, '')
        .toUpperCase(),
    )
  );
}

export function displayPath(path: string): string {
  let plain: string;
  let components: string[];
  const drive = /^\\\\\?\\([A-Za-z]:)\\(.*)$/s.exec(path);
  const unc = /^\\\\\?\\UNC\\([^\\]+)\\([^\\]+)((?:\\.*)?)$/is.exec(path);
  if (drive) {
    components = drive[2] ? drive[2].split('\\') : [];
    plain = `${drive[1]}\\${drive[2]}`;
  } else if (unc) {
    components = [unc[1]!, unc[2]!, ...unc[3]!.split('\\').slice(1)];
    plain = `\\\\${unc[1]}\\${unc[2]}${unc[3]}`;
  } else {
    return path;
  }
  const trailing = components.at(-1) === '';
  const named = trailing ? components.slice(0, -1) : components;
  return plain.length < MAX_PLAIN_PATH && named.every(plainComponent) ? plain : path;
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) return 'Unknown';
  if (bytes < 1024) return `${bytes} B`;
  const units = ['KiB', 'MiB', 'GiB', 'TiB', 'PiB'];
  let value = bytes / 1024;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  return `${new Intl.NumberFormat(undefined, { maximumFractionDigits: 1 }).format(value)} ${units[unit]}`;
}

export function formatDate(value: string | null, timeStyle: 'short' | 'medium' = 'short'): string {
  if (!value) return 'Not scanned yet';
  const date = new Date(value);
  if (Number.isNaN(date.valueOf())) return 'Date unavailable';
  return new Intl.DateTimeFormat(undefined, { dateStyle: 'medium', timeStyle }).format(date);
}

export function plural(count: number, singular: string, pluralForm = `${singular}s`): string {
  return `${count.toLocaleString()} ${count === 1 ? singular : pluralForm}`;
}

export function describeSavedRaIdentity(identity: RaIdentity) {
  switch (identity.state) {
    case 'listed_compatible':
      return 'Listed as compatible';
    case 'multiple_listings':
      return 'Listed on multiple pages';
    case 'unknown':
      return 'No match in imported public listings';
    case 'unobserved':
      return 'No saved file check';
    case 'copy_unavailable':
      return 'File unavailable';
    case 'copy_changed':
      return 'File changed since its saved check. Check it again.';
    case 'engine_changed':
      return 'Hashing engine changed. Check the file again.';
    case 'reader_changed':
      return 'File reader or validation rules changed. Check the file again.';
    case 'unsupported_system':
      return 'System unsupported';
  }
}
