/** An in-memory stand-in for Core memories, with its ordering, spoiler hiding and version guard. */
import { fn } from 'storybook/test';

import type { ApplicationClient } from '../lib/application-client';
import { ApplicationError } from '../lib/errors';

type Memories = NonNullable<ApplicationClient['memories']>;
type Memory = NonNullable<Awaited<ReturnType<Memories['read']>>>;
type BlindMode = NonNullable<ApplicationClient['blindMode']>;

/** Synthetic images drawn here, so no real screenshot or game art is used. */
const images: Record<string, { type: string; url: string }> = {};
function synthetic(name: string, color: string, width = 160, height = 120) {
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 160 120"><rect width="160" height="120" fill="${color}"/><circle cx="120" cy="34" r="16" fill="#fff8"/></svg>`;
  images[name] = { type: 'image/png', url: `data:image/svg+xml,${encodeURIComponent(svg)}` };
}
synthetic('/synthetic/sunset.png', '#b85c38');
synthetic('/synthetic/forest.png', '#2f6b45');
/** Larger than any window, so fitting it shrinks it. */
synthetic('/synthetic/mountains.png', '#40607a', 3200, 2400);

const saved = new Map<string, Memory & { image: string | null }>();
let clock = 0;
let ids = 0;

const nextImage = { path: '/synthetic/forest.png' as string | null };
const blindState = { enabled: false, updatedAt: null as string | null };

/** Start each scenario with no saved memories. */
export function resetMemories() {
  saved.clear();
  clock = 0;
  ids = 0;
  nextImage.path = '/synthetic/forest.png';
  blindState.enabled = false;
  blindState.updatedAt = null;
  saveBlindMode.mockClear();
  addMemory.mockClear();
  editMemory.mockClear();
  removeMemory.mockClear();
  exportMemoryImage.mockClear();
}

const stamp = () => `2026-12-07T10:00:${String(++clock).padStart(2, '0')}.000000000Z`;
const view = ({ image: _image, ...memory }: Memory & { image: string | null }): Memory => memory;

function store(memory: Omit<Memory, 'imageType' | 'imageBytes'>, image: string | null) {
  const entry = {
    ...memory,
    image,
    imageType: image ? (images[image]?.type ?? null) : null,
    imageBytes: image ? 2048 : null,
  };
  saved.set(memory.memoryId, entry);
  return view(entry);
}

function check(fields: Parameters<Memories['add']>[0]) {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(fields.day)) {
    throw new ApplicationError({ code: 'invalid_memory', message: 'Enter the day as YYYY-MM-DD' });
  }
  if (!fields.title.trim()) {
    throw new ApplicationError({ code: 'invalid_memory', message: 'Give the memory a title' });
  }
  return { ...fields, gameId: fields.gameId ?? null, title: fields.title.trim() };
}

function changed(): never {
  throw new ApplicationError({
    code: 'memory_changed',
    message: 'This memory changed after you read it. Read it again before changing it.',
  });
}

export function seedMemory(
  fields: Parameters<Memories['add']>[0],
  image: string | null = null,
): Memory {
  const now = stamp();
  return store(
    {
      memoryId: (++ids).toString(16).padStart(32, '0'),
      ...check(fields),
      createdAt: now,
      updatedAt: now,
    },
    image,
  );
}

/** Change a memory as RADen would, so the desktop draft's version is stale. */
export function changeElsewhere(memoryId: string, title: string) {
  const memory = saved.get(memoryId);
  if (memory) saved.set(memoryId, { ...memory, title, updatedAt: stamp() });
}

export const addMemory = fn<Memories['add']>(async (fields, imagePath) =>
  seedMemory(fields, imagePath),
);
export const editMemory = fn<Memories['edit']>(async (memoryId, expected, fields, image) => {
  const memory = saved.get(memoryId);
  if (!memory || memory.updatedAt !== expected) changed();
  const next =
    image.kind === 'replace' ? image.path : image.kind === 'remove' ? null : memory.image;
  return store({ ...view(memory), ...check(fields), updatedAt: stamp() }, next);
});
export const removeMemory = fn<Memories['remove']>(async (memoryId, expected) => {
  const memory = saved.get(memoryId);
  if (!memory || memory.updatedAt !== expected) changed();
  saved.delete(memoryId);
});
export const exportMemoryImage = fn<Memories['exportImage']>(async (memoryId, imageType) => ({
  path: `/synthetic/exports/${memoryId.slice(-4)}.${imageType.slice(6)}`,
  imageType,
  bytes: 2048,
}));

/** Change Blind as RADen would; the desktop sees it on its next read. */
export function setBlindElsewhere(enabled: boolean) {
  if (blindState.enabled !== enabled) blindState.updatedAt = stamp();
  blindState.enabled = enabled;
}

export const saveBlindMode = fn<BlindMode['save']>(async (enabled) => {
  setBlindElsewhere(enabled);
  return { ...blindState };
});
export const blindMode: BlindMode = {
  read: async () => ({ ...blindState }),
  save: saveBlindMode,
};

const PAGE = 2;

export const memories: Memories = {
  list: async (gameId, requestedReveal, after) => {
    const revealSpoilers = requestedReveal && !blindState.enabled;
    const ordered = [...saved.values()]
      .filter((memory) => gameId === null || memory.gameId === gameId)
      .sort((a, b) => b.day.localeCompare(a.day) || b.memoryId.localeCompare(a.memoryId));
    const start = after === null ? 0 : ordered.findIndex((memory) => memory.memoryId === after) + 1;
    const page = ordered.slice(start, start + PAGE);
    return {
      memories: page.map((memory) => ({
        memoryId: memory.memoryId,
        day: memory.day,
        gameId: memory.gameId,
        title: revealSpoilers || !memory.spoiler ? memory.title : null,
        favorite: memory.favorite,
        spoiler: memory.spoiler,
        hasImage: memory.image !== null,
        updatedAt: memory.updatedAt,
      })),
      nextAfter: start + PAGE < ordered.length ? (page.at(-1)?.memoryId ?? null) : null,
      blind: blindState.enabled,
    };
  },
  read: async (memoryId) => {
    const memory = saved.get(memoryId);
    return memory ? view(memory) : null;
  },
  chooseImage: async () => nextImage.path,
  add: addMemory,
  edit: editMemory,
  remove: removeMemory,
  exportImage: exportMemoryImage,
  imageUrl: (memoryId) => {
    const image = saved.get(memoryId)?.image;
    return image ? (images[image]?.url ?? '') : '';
  },
};
