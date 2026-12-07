import { useIsMutating, useMutation, useQueryClient } from '@tanstack/react-query';
import { useId, useLayoutEffect, useRef, useState } from 'react';

import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';

import { ApplicationError, errorMessage } from '../lib/errors';
import { applicationKeys, type SmartShelvesClient } from '../lib/library-queries';
import { SmartShelfDraftPreview } from './SmartShelfDraftPreview';

type SmartShelfRule = Awaited<ReturnType<SmartShelvesClient['create']>>;

function fields(rule: SmartShelfRule | null) {
  return {
    name: rule?.name ?? '',
    system: rule?.systemId?.toString() ?? '',
    query: rule?.query ?? '',
  };
}

type EditorProps = {
  clientId: string;
  service: SmartShelvesClient;
  rule: SmartShelfRule | null;
  onClose: () => void;
  onChecked: () => void;
  onSaved: (rule: SmartShelfRule) => void;
};

export function SmartShelfAuthoring({ canCreate, ...props }: EditorProps & { canCreate: boolean }) {
  const [editing, setEditing] = useState<{ rule: SmartShelfRule | null } | null>(null);
  if (editing) {
    return (
      <SmartShelfEditor
        {...props}
        rule={editing.rule}
        onClose={() => {
          setEditing(null);
          props.onClose();
        }}
        onChecked={() => {
          setEditing(null);
          props.onChecked();
        }}
        onSaved={(rule) => {
          setEditing(null);
          props.onSaved(rule);
        }}
      />
    );
  }
  if (!canCreate && !props.rule) return null;
  return (
    <Button
      type="button"
      size="sm"
      variant="secondary"
      onClick={() => setEditing({ rule: props.rule })}
    >
      {canCreate ? 'New smart shelf' : 'Edit rule'}
    </Button>
  );
}

function isRuleValidation(error: unknown) {
  return error instanceof ApplicationError && error.code === 'invalid_ra_library_shelf';
}

function SmartShelfEditor({ clientId, service, rule, onClose, onChecked, onSaved }: EditorProps) {
  const id = useId();
  const input = useRef<HTMLInputElement>(null);
  const systemInput = useRef<HTMLInputElement>(null);
  const form = useRef<HTMLFormElement>(null);
  const updated = useRef<HTMLHeadingElement>(null);
  const [expected, setExpected] = useState(rule?.revision ?? '');
  const [draft, setDraft] = useState(() => fields(rule));
  const [preview, setPreview] = useState<{ systemId: number | null; query: string | null } | null>(
    null,
  );
  const cache = useQueryClient();
  const key = applicationKeys.smartShelves(clientId);
  const mutationKey = [...key, 'save'] as const;
  const pending = useIsMutating({ mutationKey, exact: true }) > 0;

  const save = useMutation({
    mutationKey,
    networkMode: 'always',
    retry: false,
    gcTime: 0,
    mutationFn: async (request: Parameters<SmartShelvesClient['create']>[0]) =>
      rule
        ? service.edit(rule.shelfId, expected, request)
        : { state: 'saved' as const, shelf: await service.create(request) },
    onSuccess: () => {
      void cache.invalidateQueries({ queryKey: key });
    },
    onError: (error) => {
      if (!rule && !isRuleValidation(error)) void cache.invalidateQueries({ queryKey: key });
    },
  });
  const unconfirmed = !rule && save.isError && !isRuleValidation(save.error);
  const conflict = save.data?.state === 'changed' ? save.data.shelf : undefined;
  useLayoutEffect(() => {
    input.current?.focus();
  }, []);
  useLayoutEffect(() => {
    if (conflict && form.current?.contains(document.activeElement)) {
      updated.current?.focus({ preventScroll: true });
      updated.current?.scrollIntoView({ block: 'center' });
    }
  }, [conflict]);

  function accept(latest: SmartShelfRule, useLatest: boolean) {
    setExpected(latest.revision);
    if (useLatest) {
      setDraft(fields(latest));
      setPreview(null);
    }
    save.reset();
    input.current?.focus();
  }

  function update(field: keyof typeof draft, value: string) {
    setDraft((current) => ({ ...current, [field]: value }));
    if (field === 'query') setPreview(null);
    if (save.isError && !unconfirmed) save.reset();
  }

  return (
    <form
      ref={form}
      className="smart-shelf-editor"
      aria-labelledby={`${id}-title`}
      onSubmit={(event) => {
        event.preventDefault();
        if (
          !draft.name.trim() ||
          conflict ||
          unconfirmed ||
          cache.isMutating({ mutationKey, exact: true })
        )
          return;
        save.mutate(
          {
            name: draft.name,
            systemId: draft.system === '' ? null : Number(draft.system),
            query: draft.query.trim() || null,
          },
          {
            onSuccess: (result) => {
              if (result.state === 'saved') onSaved(result.shelf);
            },
          },
        );
      }}
    >
      <h3 id={`${id}-title`}>{rule ? 'Edit smart shelf' : 'New smart shelf'}</h3>
      <label htmlFor={`${id}-name`}>Shelf name</label>
      <Input
        ref={input}
        id={`${id}-name`}
        value={draft.name}
        required
        readOnly={pending}
        onChange={(event) => update('name', event.currentTarget.value)}
      />
      <label htmlFor={`${id}-system`}>RetroAchievements system ID</label>
      <Input
        ref={systemInput}
        id={`${id}-system`}
        type="number"
        min={1}
        max={0xffff_ffff}
        step={1}
        placeholder="All systems"
        value={draft.system}
        readOnly={pending}
        onInput={() => setPreview(null)}
        onChange={(event) => update('system', event.currentTarget.value)}
      />
      <label htmlFor={`${id}-query`}>Game title or RA ID</label>
      <Input
        id={`${id}-query`}
        placeholder="All titles"
        value={draft.query}
        readOnly={pending}
        onChange={(event) => update('query', event.currentTarget.value)}
      />
      {save.isError && (
        <p role="alert">
          {unconfirmed
            ? 'Couldn’t confirm the new shelf. Check your saved shelves before creating it again.'
            : errorMessage(save.error)}
        </p>
      )}
      <div className="smart-shelf-editor-actions">
        <Button
          type="submit"
          size="sm"
          disabled={pending || Boolean(conflict) || unconfirmed || !draft.name.trim()}
          focusableWhenDisabled
        >
          {pending ? 'Saving smart shelf…' : 'Save smart shelf'}
        </Button>
        <Button
          type="button"
          size="sm"
          variant="secondary"
          disabled={pending}
          aria-controls={`${id}-preview`}
          aria-expanded={preview !== null}
          onClick={() => {
            if (preview) setPreview(null);
            else if (systemInput.current?.reportValidity()) {
              setPreview({
                systemId: draft.system === '' ? null : Number(draft.system),
                query: draft.query.trim() || null,
              });
            }
          }}
        >
          Preview matches
        </Button>
        {unconfirmed && (
          <Button type="button" size="sm" variant="secondary" onClick={onChecked}>
            Check saved shelves
          </Button>
        )}
        <Button
          type="button"
          size="sm"
          variant="secondary"
          disabled={pending}
          focusableWhenDisabled
          onClick={onClose}
        >
          Cancel
        </Button>
      </div>
      <div id={`${id}-preview`}>
        {preview && (
          <SmartShelfDraftPreview
            clientId={clientId}
            service={service}
            id={`${id}-matches`}
            {...preview}
          />
        )}
      </div>
      {conflict && (
        <section className="smart-shelf-conflict" aria-labelledby={`${id}-conflict`}>
          <h4 ref={updated} id={`${id}-conflict`} tabIndex={-1}>
            This smart shelf changed
          </h4>
          <p>Review the current saved rule before saving your draft.</p>
          <dl>
            <dt>Shelf name</dt>
            <dd>{conflict.name}</dd>
            <dt>System</dt>
            <dd>{conflict.systemId ? `RA system ${conflict.systemId}` : 'All systems'}</dd>
            <dt>Game title or RA ID</dt>
            <dd>{conflict.query ?? 'All titles'}</dd>
          </dl>
          <div className="smart-shelf-editor-actions">
            <Button
              type="button"
              size="sm"
              variant="secondary"
              onClick={() => accept(conflict, false)}
            >
              Keep my draft
            </Button>
            <Button
              type="button"
              size="sm"
              variant="secondary"
              onClick={() => accept(conflict, true)}
            >
              Load saved rule
            </Button>
          </div>
        </section>
      )}
    </form>
  );
}
