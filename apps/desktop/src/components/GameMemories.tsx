import {
  keepPreviousData,
  useInfiniteQuery,
  useIsMutating,
  useMutation,
  useQuery,
  useQueryClient,
} from '@tanstack/react-query';
import { useEffect, useId, useRef, useState } from 'react';

import { ApplicationError, errorMessage } from '../lib/errors';
import {
  applicationKeys,
  type BlindModeClient,
  blindModeQueryOptions,
  type MemoriesClient,
  type Memory,
  type MemoryFields,
  type MemoryImageEdit,
  type MemorySummary,
} from '../lib/library-queries';
import { MemoryImageViewer } from './MemoryImageViewer';
import { Button } from './ui/button';
import { Input } from './ui/input';

type Props = {
  clientId: string;
  gameId: number;
  service: MemoriesClient;
  blindMode?: BlindModeClient | null;
};

/** A draft edits a new memory, or the version of a saved memory it opened. */
type Draft = {
  memoryId: string | null;
  /** An edit keeps the memory's saved game, even if RADen moved it after this list loaded. */
  gameId: number | null;
  expectedUpdatedAt: string | null;
  hadImage: boolean;
  day: string;
  title: string;
  note: string;
  favorite: boolean;
  spoiler: boolean;
  image: MemoryImageEdit;
};
type Focus = 'draft' | 'detail' | 'add' | 'confirm' | 'remove' | 'image';

function changed(error: unknown) {
  return error instanceof ApplicationError && error.code === 'memory_changed';
}

/** Today's date in the device's time zone, as the day input expects. */
function today() {
  const now = new Date();
  const pad = (value: number) => String(value).padStart(2, '0');
  return `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`;
}

function fileName(path: string) {
  return path.split(/[\\/]/).pop() || path;
}

function imageLabel(draft: Draft) {
  if (draft.image.kind === 'replace') return `New image: ${fileName(draft.image.path)}`;
  if (draft.image.kind === 'remove' || !draft.hadImage) return 'No image';
  return 'Keeping the saved image';
}

export function GameMemories({ clientId, gameId, service, blindMode }: Props) {
  const id = useId();
  const queryClient = useQueryClient();
  const [reveal, setReveal] = useState(false);
  const [openId, setOpenId] = useState<string | null>(null);
  const [draft, setDraft] = useState<Draft | null>(null);
  const [confirmRemove, setConfirmRemove] = useState(false);
  const [viewing, setViewing] = useState(false);
  const [exported, setExported] = useState<string | null>(null);
  const [exportError, setExportError] = useState<unknown>(null);
  const draftHeading = useRef<HTMLHeadingElement>(null);
  const detailHeading = useRef<HTMLHeadingElement>(null);
  const addButton = useRef<HTMLButtonElement>(null);
  const detailSection = useRef<HTMLElement>(null);
  const confirmButton = useRef<HTMLButtonElement>(null);
  const removeButton = useRef<HTMLButtonElement>(null);
  const imageButton = useRef<HTMLButtonElement>(null);
  // Move focus after the focused control unmounts, so keyboard and controller users keep their place.
  const pendingFocus = useRef<Focus | null>(null);
  const allKey = ['memories', clientId] as const;
  const mutationKey = [...allKey, 'write'] as const;
  const busy = useIsMutating({ mutationKey }) > 0;
  const blindQuery = useQuery(blindModeQueryOptions(clientId, blindMode ?? null));
  const blind = blindQuery.data?.enabled ?? false;
  // Blind overrides the list reveal; the reveal itself resets when Blind turns on.
  const showSpoilers = reveal && !blind;
  const available = () => !queryClient.isMutating({ mutationKey });

  const list = useInfiniteQuery({
    queryKey: [...allKey, 'game', gameId, showSpoilers],
    queryFn: ({ pageParam }) => service.list(gameId, showSpoilers, pageParam),
    initialPageParam: null as string | null,
    getNextPageParam: (last) => last.nextAfter ?? undefined,
    // Keep the list in place while the other version loads. Cards hide spoilers from
    // `showSpoilers` itself, so a kept revealed page never shows them after hiding.
    placeholderData: keepPreviousData,
    networkMode: 'always',
    retry: false,
  });
  const opened = useQuery({
    queryKey: [...allKey, 'memory', openId],
    queryFn: () => (openId ? service.read(openId) : null),
    enabled: openId !== null,
    networkMode: 'always',
    retry: false,
  });
  const write = useMutation({
    mutationKey,
    mutationFn: (draft: Draft) => {
      const fields: MemoryFields = {
        day: draft.day,
        gameId: draft.gameId,
        title: draft.title,
        note: draft.note,
        favorite: draft.favorite,
        spoiler: draft.spoiler,
      };
      if (draft.memoryId === null || draft.expectedUpdatedAt === null) {
        return service.add(fields, draft.image.kind === 'replace' ? draft.image.path : null);
      }
      return service.edit(draft.memoryId, draft.expectedUpdatedAt, fields, draft.image);
    },
    networkMode: 'always',
    retry: false,
    onSuccess: (memory) => {
      pendingFocus.current = 'detail';
      queryClient.setQueryData([...allKey, 'memory', memory.memoryId], memory);
      setOpenId(memory.memoryId);
      setDraft(null);
    },
    // Refresh after a refusal too, so the saved memory is visible beside the kept draft.
    onSettled: () => queryClient.invalidateQueries({ queryKey: allKey }),
  });
  const remove = useMutation({
    mutationKey,
    mutationFn: (memory: Memory) => service.remove(memory.memoryId, memory.updatedAt),
    networkMode: 'always',
    retry: false,
    onSuccess: () => {
      pendingFocus.current = 'add';
      setOpenId(null);
    },
    onError: () => {
      pendingFocus.current = 'remove';
    },
    onSettled: () => {
      setConfirmRemove(false);
      return queryClient.invalidateQueries({ queryKey: allKey });
    },
  });

  const openedSettled = openId !== null && !opened.isFetching;
  useEffect(() => {
    const targets = {
      draft: draftHeading,
      detail: detailHeading,
      add: addButton,
      confirm: confirmButton,
      remove: removeButton,
      image: imageButton,
    };
    const pending = pendingFocus.current;
    // A memory that could not be opened has no heading, so its section takes focus instead.
    const target =
      pending &&
      (targets[pending].current ??
        (pending === 'detail' && openedSettled ? detailSection.current : null));
    if (target) {
      target.focus();
      pendingFocus.current = null;
    }
  });

  const memory = opened.isSuccess ? opened.data : null;

  // When Blind turns on, close the list reveal and an opened spoiler memory in the same render,
  // so their titles, notes and images are not shown again. An unsaved draft stays open: closing
  // it would discard the player's typing, and the player is already looking at its text. Its
  // Cancel then returns to the list, not to the closed memory.
  const [blindSeen, setBlindSeen] = useState(blind);
  const [closedByBlind, setClosedByBlind] = useState(false);
  if (blind !== blindSeen) {
    setBlindSeen(blind);
    if (blind) {
      setReveal(false);
      if (openId !== null && memory?.spoiler !== false) {
        // Read before the section unmounts: only focus inside it, or in its image viewer, needs a
        // new place.
        setClosedByBlind(
          viewing || (detailSection.current?.contains(document.activeElement) ?? false),
        );
        setViewing(false);
        setOpenId(null);
      }
    }
  }
  useEffect(() => {
    if (!closedByBlind) return;
    setClosedByBlind(false);
    addButton.current?.focus();
  }, [closedByBlind]);

  // The core applies Blind to every list. A page that disagrees with the shown choice means one
  // of them is out of date, for example after a change in RADen, so read both again.
  const listBlind = list.isPlaceholderData ? undefined : list.data?.pages.at(-1)?.blind;
  const blindKnown = blindQuery.isSuccess;
  useEffect(() => {
    if (blindKnown && listBlind !== undefined && listBlind !== blind) {
      void queryClient.invalidateQueries({ queryKey: applicationKeys.blindMode(clientId) });
      void queryClient.invalidateQueries({ queryKey: ['memories', clientId] });
    }
  }, [blindKnown, listBlind, blind, queryClient, clientId]);
  // A memory that lost its image elsewhere has nothing to view, and must not reopen the viewer
  // if an image is added again later.
  if (viewing && memory && !memory.imageType) setViewing(false);
  const memories = list.data?.pages.flatMap((page) => page.memories) ?? [];

  function resetMessages() {
    setViewing(false);
    write.reset();
    remove.reset();
    setConfirmRemove(false);
    setExported(null);
    setExportError(null);
  }

  function open(memoryId: string) {
    resetMessages();
    setDraft(null);
    pendingFocus.current = 'detail';
    setOpenId(memoryId);
  }

  function startAdd() {
    resetMessages();
    setOpenId(null);
    pendingFocus.current = 'draft';
    setDraft({
      memoryId: null,
      gameId,
      expectedUpdatedAt: null,
      hadImage: false,
      day: today(),
      title: '',
      note: '',
      favorite: false,
      spoiler: false,
      image: { kind: 'keep' },
    });
  }

  function startEdit(saved: Memory) {
    resetMessages();
    pendingFocus.current = 'draft';
    setDraft({
      memoryId: saved.memoryId,
      gameId: saved.gameId,
      expectedUpdatedAt: saved.updatedAt,
      hadImage: saved.imageType !== null,
      day: saved.day,
      title: saved.title,
      note: saved.note,
      favorite: saved.favorite,
      spoiler: saved.spoiler,
      image: { kind: 'keep' },
    });
  }

  async function chooseImage() {
    if (!draft) return;
    const path = await service.chooseImage();
    if (path) setDraft((current) => current && { ...current, image: { kind: 'replace', path } });
  }

  function setImage(image: MemoryImageEdit) {
    pendingFocus.current = 'image';
    setDraft((current) => current && { ...current, image });
  }

  async function exportImage(saved: Memory) {
    if (!saved.imageType) return;
    write.reset();
    remove.reset();
    setExported(null);
    setExportError(null);
    try {
      const result = await service.exportImage(saved.memoryId, saved.imageType);
      if (result) setExported(result.path);
    } catch (error) {
      setExportError(error);
    }
  }

  return (
    <section className="ra-setup-form game-memories" aria-labelledby={`${id}-heading`}>
      <h2 id={`${id}-heading`}>Memories</h2>
      <p id={`${id}-local`}>
        Private notes and images for this game. They stay in this workspace and do not change
        points, awards, sessions or playtime.
      </p>
      <div className="ra-setup-actions">
        <Button
          ref={addButton}
          type="button"
          disabled={draft !== null || busy}
          focusableWhenDisabled
          onClick={startAdd}
        >
          Add memory
        </Button>
        <label className="memory-check">
          {/* aria-disabled keeps focus here if Blind turns on while the checkbox is focused. */}
          <input
            type="checkbox"
            checked={showSpoilers}
            aria-disabled={blind || undefined}
            aria-describedby={blind ? `${id}-blind` : undefined}
            onChange={(event) => {
              if (!blind) setReveal(event.currentTarget.checked);
            }}
          />
          Show spoilers in this list
        </label>
      </div>

      {blind && (
        <p id={`${id}-blind`}>
          Blind is on, so spoiler titles stay hidden in this list. Open one memory to see it.
        </p>
      )}
      {list.isPending && <p role="status">Checking saved memories…</p>}
      {list.isError && (
        <div role="status">
          <p>Could not list memories. {errorMessage(list.error)}</p>
          <Button
            type="button"
            variant="link"
            disabled={list.isFetching}
            focusableWhenDisabled
            onClick={() => void list.refetch()}
          >
            List memories again
          </Button>
        </div>
      )}
      {list.isSuccess && memories.length === 0 && <p>No memories are saved for this game.</p>}
      {memories.length > 0 && (
        <ul className="memory-list" aria-label="Saved memories">
          {memories.map((item, index) => (
            <MemoryCard
              key={item.memoryId}
              item={item}
              hidden={item.title === null || (item.spoiler && !showSpoilers)}
              sameDay={
                memories.slice(0, index).filter((other) => other.day === item.day && other.spoiler)
                  .length
              }
              imageUrl={service.imageUrl}
              current={item.memoryId === openId}
              disabled={draft !== null || busy}
              onOpen={() => open(item.memoryId)}
            />
          ))}
        </ul>
      )}
      {list.hasNextPage && (
        <Button
          type="button"
          variant="secondary"
          disabled={list.isFetchingNextPage}
          focusableWhenDisabled
          onClick={() => void list.fetchNextPage()}
        >
          Show more memories
        </Button>
      )}

      {openId !== null && !draft && (
        <section
          ref={detailSection}
          className="memory-detail"
          aria-labelledby={memory ? `${id}-detail-heading` : undefined}
          aria-label={memory ? undefined : 'Opened memory'}
          tabIndex={-1}
        >
          {opened.isPending && <p role="status">Opening the memory…</p>}
          {opened.isError && (
            <p role="status">Could not open this memory. {errorMessage(opened.error)}</p>
          )}
          {opened.isSuccess && !memory && <p role="status">This memory is no longer saved.</p>}
          {memory && (
            <>
              <h3 id={`${id}-detail-heading`} tabIndex={-1} ref={detailHeading}>
                {memory.title}
              </h3>
              <p className="memory-meta">
                {memory.day}
                {memory.favorite && ' · Favorite'}
                {memory.spoiler && ' · Spoiler'}
                {memory.imageType && ' · Has an image'}
              </p>
              {memory.gameId !== gameId && (
                <p>
                  This memory now belongs to{' '}
                  {memory.gameId === null ? 'no game' : `game ${memory.gameId}`}. Editing keeps
                  that.
                </p>
              )}
              {memory.imageType && (
                <>
                  <img
                    className="memory-image"
                    src={service.imageUrl(memory.memoryId, memory.updatedAt)}
                    alt=""
                    decoding="async"
                  />
                  <MemoryImageViewer
                    key={memory.memoryId}
                    title={memory.title}
                    src={service.imageUrl(memory.memoryId, memory.updatedAt)}
                    open={viewing}
                    onOpenChange={setViewing}
                  />
                </>
              )}
              {memory.note && <p className="memory-note">{memory.note}</p>}
              <div className="ra-setup-actions">
                <Button
                  type="button"
                  variant="secondary"
                  disabled={busy}
                  focusableWhenDisabled
                  onClick={() => startEdit(memory)}
                >
                  Edit memory
                </Button>
                {memory.imageType && (
                  <Button type="button" variant="secondary" onClick={() => setViewing(true)}>
                    View image
                  </Button>
                )}
                {memory.imageType && (
                  <Button
                    type="button"
                    variant="secondary"
                    disabled={busy}
                    focusableWhenDisabled
                    onClick={() => void exportImage(memory)}
                  >
                    Save a copy of the image
                  </Button>
                )}
                {confirmRemove ? (
                  <>
                    <Button
                      ref={confirmButton}
                      type="button"
                      disabled={busy}
                      focusableWhenDisabled
                      onClick={() => {
                        if (!available()) return;
                        write.reset();
                        setExported(null);
                        setExportError(null);
                        remove.mutate(memory);
                      }}
                    >
                      Remove memory and image
                    </Button>
                    <Button
                      type="button"
                      variant="secondary"
                      disabled={busy}
                      focusableWhenDisabled
                      onClick={() => {
                        pendingFocus.current = 'remove';
                        setConfirmRemove(false);
                      }}
                    >
                      Keep memory
                    </Button>
                  </>
                ) : (
                  <Button
                    ref={removeButton}
                    type="button"
                    variant="secondary"
                    disabled={busy}
                    focusableWhenDisabled
                    onClick={() => {
                      remove.reset();
                      pendingFocus.current = 'confirm';
                      setConfirmRemove(true);
                    }}
                  >
                    Remove memory
                  </Button>
                )}
              </div>
            </>
          )}
        </section>
      )}

      {draft && (
        <form
          aria-labelledby={`${id}-draft-heading`}
          aria-describedby={`${id}-local`}
          method="post"
          onSubmit={(event) => {
            event.preventDefault();
            if (!available()) return;
            remove.reset();
            write.mutate(draft);
          }}
        >
          <h3 id={`${id}-draft-heading`} tabIndex={-1} ref={draftHeading}>
            {draft.memoryId ? 'Edit memory' : 'New memory'}
          </h3>
          <div className="memory-fields">
            <div className="ra-setup-field">
              <label htmlFor={`${id}-day`}>Day</label>
              <Input
                id={`${id}-day`}
                name="day"
                type="date"
                required
                min="0001-01-01"
                max="9999-12-31"
                value={draft.day}
                onChange={(event) => setDraft({ ...draft, day: event.currentTarget.value })}
              />
            </div>
            <div className="ra-setup-field">
              <label htmlFor={`${id}-title`}>Title</label>
              <Input
                id={`${id}-title`}
                name="title"
                required
                autoComplete="off"
                value={draft.title}
                onChange={(event) => setDraft({ ...draft, title: event.currentTarget.value })}
              />
            </div>
          </div>
          <div className="ra-setup-field memory-note-field">
            <label htmlFor={`${id}-note`}>Note</label>
            <textarea
              id={`${id}-note`}
              className="ui-input"
              name="note"
              rows={4}
              value={draft.note}
              onChange={(event) => setDraft({ ...draft, note: event.currentTarget.value })}
            />
          </div>
          <div className="ra-setup-actions">
            <label className="memory-check">
              <input
                type="checkbox"
                name="favorite"
                checked={draft.favorite}
                onChange={(event) => setDraft({ ...draft, favorite: event.currentTarget.checked })}
              />
              Favorite
            </label>
            <label className="memory-check">
              <input
                type="checkbox"
                name="spoiler"
                checked={draft.spoiler}
                aria-describedby={`${id}-spoiler-help`}
                onChange={(event) => setDraft({ ...draft, spoiler: event.currentTarget.checked })}
              />
              Spoiler
            </label>
          </div>
          <p id={`${id}-spoiler-help`}>
            The memory list hides a spoiler’s title and image until you show spoilers. Blind keeps
            them hidden.
          </p>
          <fieldset className="memory-image-choice">
            <legend>Image</legend>
            <p id={`${id}-image-help`}>
              {imageLabel(draft)}. Choose a PNG, JPEG, WebP or GIF image of 8 MiB or less. RAbbitDen
              saves a copy and does not change the original file.
            </p>
            <div className="ra-setup-actions">
              <Button
                ref={imageButton}
                type="button"
                variant="secondary"
                aria-describedby={`${id}-image-help`}
                onClick={() => void chooseImage()}
              >
                Choose image
              </Button>
              {(draft.image.kind === 'replace' ||
                (draft.hadImage && draft.image.kind !== 'remove')) && (
                <Button
                  type="button"
                  variant="secondary"
                  onClick={() =>
                    setImage({ kind: draft.image.kind === 'replace' ? 'keep' : 'remove' })
                  }
                >
                  {draft.image.kind === 'replace' ? 'Clear chosen image' : 'Remove image'}
                </Button>
              )}
              {draft.hadImage && draft.image.kind !== 'keep' && (
                <Button
                  type="button"
                  variant="secondary"
                  onClick={() => setImage({ kind: 'keep' })}
                >
                  Keep saved image
                </Button>
              )}
            </div>
          </fieldset>
          <div className="ra-setup-actions">
            <Button type="submit" disabled={busy} focusableWhenDisabled>
              Save memory
            </Button>
            <Button
              type="button"
              variant="secondary"
              disabled={busy}
              focusableWhenDisabled
              onClick={() => {
                write.reset();
                pendingFocus.current = draft.memoryId && openId !== null ? 'detail' : 'add';
                setDraft(null);
              }}
            >
              Cancel
            </Button>
          </div>
        </form>
      )}

      <div role="status">
        {write.isPending && <p>Saving the memory…</p>}
        {remove.isPending && <p>Removing the memory…</p>}
        {!busy && write.isError && (
          <p>
            {changed(write.error)
              ? 'This memory changed after you opened it, so your changes were not saved. Select Cancel to see the saved version, then edit it again.'
              : errorMessage(write.error)}
          </p>
        )}
        {!busy && write.isSuccess && <p>Memory saved.</p>}
        {!busy && remove.isError && (
          <p>
            {changed(remove.error)
              ? 'This memory changed after you opened it, so it was not removed. Review it, then try again.'
              : errorMessage(remove.error)}
          </p>
        )}
        {!busy && remove.isSuccess && <p>Memory and image removed.</p>}
        {exported && <p>Saved a copy of the image to {exported}. RAbbitDen did not share it.</p>}
        {exportError !== null && <p>Could not save a copy. {errorMessage(exportError)}</p>}
      </div>
    </section>
  );
}

function MemoryCard({
  item,
  hidden,
  sameDay,
  imageUrl,
  current,
  disabled,
  onOpen,
}: {
  item: MemorySummary;
  /** Whether the title and image stay hidden; a kept revealed page may still carry them. */
  hidden: boolean;
  /** How many spoilers on the same day come before this one, so each has its own name. */
  sameDay: number;
  imageUrl: MemoriesClient['imageUrl'];
  current: boolean;
  disabled: boolean;
  onOpen: () => void;
}) {
  const hiddenName = `Spoiler hidden · ${item.day}${sameDay > 0 ? ` (${sameDay + 1})` : ''}`;
  return (
    <li className="memory-card" aria-current={current || undefined}>
      {item.hasImage && !hidden ? (
        <img
          className="memory-thumbnail"
          src={imageUrl(item.memoryId, item.updatedAt)}
          alt=""
          loading="lazy"
          decoding="async"
        />
      ) : (
        <span className="memory-thumbnail memory-thumbnail-empty" aria-hidden="true">
          {hidden ? 'Spoiler' : item.hasImage ? '' : 'No image'}
        </span>
      )}
      <Button
        type="button"
        variant="link"
        disabled={disabled}
        focusableWhenDisabled
        onClick={onOpen}
      >
        {hidden ? hiddenName : (item.title ?? hiddenName)}
      </Button>
      <span className="memory-meta">
        {item.day}
        {item.favorite && ' · Favorite'}
        {item.spoiler && ' · Spoiler'}
      </span>
    </li>
  );
}
