import {
  skipToken,
  useInfiniteQuery,
  useIsMutating,
  useMutation,
  useMutationState,
  useQuery,
  useQueryClient,
} from '@tanstack/react-query';
import { Link, useRouter } from '@tanstack/react-router';
import {
  useCallback,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
  type MouseEvent,
} from 'react';

import { Button } from '@/components/ui/button';
import { NativeSelect } from '@/components/ui/native-select';

import { useApplication } from '../lib/application-context';
import { ApplicationError, errorMessage } from '../lib/errors';
import { displayPath, folderName, formatDate } from '../lib/format';
import {
  activeRetroArchTarget,
  applicationKeys,
  refreshRecentRetroArchPlay,
  refreshSaveHistory,
  retroArchActivityKey,
  retroArchCopyRefused,
  retroArchLaunchFromRequest,
  retroArchPlayKey,
  retroArchLaunchOwner,
  retroArchRawCartridgePlayKey,
  sameRetroArchPlayTarget,
  type retroArchPlayProfile,
  savedRetroArchQueryOptions,
  useRetroArchWindow,
  type RetroArchPlayOutcome,
  type RetroArchPlayTarget,
  type RetroArchSetupClient,
  type RetroArchSetupSystem,
  type SavedSnapshot,
} from '../lib/library-queries';
import { LaunchReviewSheet } from './LaunchReviewSheet';
import { RetroArchRecoveryFiles } from './RetroArchRecoveryFiles';
import { RetroArchRequestDetails } from './RetroArchRequestDetails';
import { ReceiveCartridgeSave } from './SaveHandoff';

type PlayResult = Awaited<ReturnType<RetroArchSetupClient['play']>>;
type PlayCommand = Parameters<RetroArchSetupClient['play']>[0];
type LaunchRequest = {
  command: PlayCommand;
  fileName: string;
  savedStartAt: string | null;
  checkpointPrefix: readonly unknown[];
  outcomeKey: readonly unknown[];
  playTarget: RetroArchPlayTarget | null;
};

export function RetroArchPlay({
  clientId,
  service,
  copyId,
  fileName,
  sourceSha256,
  pageGameId,
  raHash,
  surface = 'library',
  allowStart = true,
  isFileCheckPending,
  onPrimaryAction,
  onViewSession,
  onCopyRecoveryChange,
  expectedOwnerGameId,
  verifiedUnowned = false,
  listingCaptureSha256,
  gameBoyColorRaw = false,
  system = 'nes_famicom',
  profile = 'windows',
  saveReview,
}: {
  clientId: string;
  service: RetroArchSetupClient;
  copyId: string;
  fileName: string;
  sourceSha256: string;
  pageGameId?: number | undefined;
  raHash?: string | undefined;
  surface?: 'game' | 'home' | 'library';
  allowStart?: boolean;
  isFileCheckPending?: (() => boolean) | undefined;
  onPrimaryAction?: ((action: HTMLElement | null) => void) | undefined;
  onViewSession?: ((event?: MouseEvent<HTMLAnchorElement>) => void) | undefined;
  onCopyRecoveryChange?: ((target: RetroArchPlayTarget | null) => void) | undefined;
  expectedOwnerGameId?: number | null | undefined;
  verifiedUnowned?: boolean;
  listingCaptureSha256?: string | undefined;
  gameBoyColorRaw?: boolean;
  system?: RetroArchSetupSystem;
  profile?: NonNullable<ReturnType<typeof retroArchPlayProfile>>;
  saveReview?: { snapshot: SavedSnapshot; checkedSystemId: number } | undefined;
}) {
  const reviewedSave = saveReview?.snapshot;
  const reviewedContext = reviewedSave?.context;
  const reviewingCartridgeSave = reviewedContext?.format === 'srm';
  const reviewedCheckpointId =
    reviewedContext?.format === 'retroarch_state_auto' ? reviewedSave?.id : undefined;
  const [keepLocalSaveSelected, setKeepLocalSave] = useState(reviewingCartridgeSave);
  const [keepCheckpointSelected, setKeepCheckpoint] = useState(false);
  const [review, setReview] = useState<LaunchRequest | null>(null);
  const confirmedReview = useRef<LaunchRequest | null>(null);
  const router = useRouter();
  const sessionNavigation = useRef<{
    origin: typeof router.history.location;
    request: LaunchRequest;
  } | null>(null);
  const [checkpointOpen, setCheckpointOpen] = useState(reviewedCheckpointId !== undefined);
  const [saveHistoryOpen, setSaveHistoryOpen] = useState(reviewingCartridgeSave);
  const [snapshotId, setSnapshotId] = useState(
    reviewingCartridgeSave ? (reviewedSave?.id ?? '') : '',
  );
  const inputId = useId();
  const snapshotSelect = useRef<HTMLSelectElement>(null);
  const checkpointDetails = useRef<HTMLDetailsElement>(null);
  const gameBoyColor = profile === 'linux_game_boy_color' || profile === 'windows_game_boy_color';
  const superNintendo = system === 'super_nintendo';
  const gameBoyAdvance = system === 'game_boy_advance';
  const rawCartridge = superNintendo || gameBoyAdvance;
  const needsListingCapture = gameBoyColor || rawCartridge;
  const gameBoy = system === 'game_boy' && !gameBoyColor;
  const windows =
    profile === 'windows' ||
    profile === 'windows_game_boy_color' ||
    profile === 'windows_super_nintendo' ||
    profile === 'windows_game_boy_advance';
  const homeColor = surface === 'home' && gameBoyColor;
  const canKeepCartridgeSave = !rawCartridge && (!gameBoyColor || gameBoyColorRaw);
  const keepLocalSave = canKeepCartridgeSave && keepLocalSaveSelected;
  const hasSaveScope = canKeepCartridgeSave && pageGameId !== undefined && raHash !== undefined;
  const hasCheckpointScope =
    (canKeepCartridgeSave || rawCartridge) &&
    pageGameId !== undefined &&
    raHash !== undefined &&
    (!needsListingCapture || listingCaptureSha256 !== undefined);
  const keepCheckpoint = hasCheckpointScope && keepCheckpointSelected;
  const queryClient = useQueryClient();
  const savedOptions = savedRetroArchQueryOptions(clientId, service, system);
  const saved = useQuery(savedOptions);
  const playKey = retroArchPlayKey(clientId);
  const mutationKey = rawCartridge
    ? retroArchRawCartridgePlayKey(clientId, copyId, sourceSha256, system)
    : ([
        ...playKey,
        copyId,
        sourceSha256,
        system,
        pageGameId,
        ...(gameBoyColor ? [profile, listingCaptureSha256] : []),
      ] as const);
  const outcomeKey = [
    ...mutationKey,
    'outcome',
    ...(rawCartridge
      ? surface !== 'library'
        ? [listingCaptureSha256, expectedOwnerGameId]
        : []
      : [expectedOwnerGameId]),
  ] as const;
  const recoveryScope = ['retroarch-recovery-files', clientId, copyId, sourceSha256] as const;
  const recoveryKey = [...recoveryScope, 'cartridge_save'] as const;
  const checkpointRecoveryKey = [...recoveryScope, 'checkpoint'] as const;
  const historyKey = [...mutationKey, 'save-history', raHash] as const;
  const checkpointPrefix = [
    ...mutationKey,
    'checkpoint',
    raHash,
    ...(rawCartridge ? [pageGameId] : []),
  ] as const;
  const checkpointKey = [...checkpointPrefix, expectedOwnerGameId, reviewedCheckpointId] as const;
  const checkpointSelection: [color?: boolean, reviewedId?: string] = reviewedCheckpointId
    ? [gameBoyColor, reviewedCheckpointId]
    : gameBoyColor
      ? [true]
      : [];
  const saveFileKey = ['retroarch-save-file', clientId] as const;
  const saveFileBusy = useIsMutating({ mutationKey: saveFileKey }) > 0;
  const exportSave = useMutation({
    mutationKey: [...saveFileKey, 'export'],
    mutationFn: (request: Parameters<RetroArchSetupClient['exportSave']>) =>
      service.exportSave(...request),
    networkMode: 'always',
    retry: false,
  });
  const exportSaveReceipt = useMutation({
    mutationKey: [...saveFileKey, 'receipt'],
    mutationFn: (request: Parameters<RetroArchSetupClient['exportSaveReceipt']>) =>
      service.exportSaveReceipt(...request),
    networkMode: 'always',
    retry: false,
  });
  const compareSave = useMutation({
    mutationKey: [...saveFileKey, 'compare'],
    mutationFn: (request: Parameters<RetroArchSetupClient['compareSave']>) =>
      service.compareSave(...request),
    networkMode: 'always',
    retry: false,
  });
  const localLaunch = useMutationState({
    filters: {
      mutationKey,
      exact: true,
      status: 'pending',
      predicate: (mutation) => {
        const owner = retroArchLaunchOwner(mutation.state.variables);
        return (
          surface === 'library' ||
          expectedOwnerGameId === undefined ||
          owner === expectedOwnerGameId
        );
      },
    },
    select: (mutation) => {
      const captured = retroArchLaunchFromRequest(mutation.state.variables);
      return {
        id: mutation.mutationId,
        captured,
        keepsCartridgeSave: captured?.session === 'record_local_save',
      };
    },
  }).at(-1);
  const playTarget: RetroArchPlayTarget | undefined =
    pageGameId === undefined || raHash === undefined
      ? undefined
      : {
          copyId,
          fileName,
          sourceSha256,
          system,
          pageGameId,
          raHash,
          ...(listingCaptureSha256 ? { listingCaptureSha256 } : {}),
        };
  const capturedLaunch = localLaunch?.captured;
  const canViewSubmittedSession =
    sameRetroArchPlayTarget(capturedLaunch?.target, playTarget) &&
    (capturedLaunch?.ownerGameId === expectedOwnerGameId ||
      (capturedLaunch?.ownerGameId === null && verifiedUnowned));
  const localLaunchId = localLaunch?.id;
  const submitting = useIsMutating({ mutationKey: playKey }) > 0;
  const { client: application, retroArchActivity: current } = useApplication();
  const activity = current.data;
  const active = activity?.state === 'running' ? activity.request : null;
  const nativeBusy = activity !== undefined && activity.state !== 'idle';
  const matchingActive =
    active !== null &&
    sameRetroArchPlayTarget(activeRetroArchTarget(active), playTarget) &&
    (active.ownerGameId === expectedOwnerGameId ||
      (active.ownerGameId === null && verifiedUnowned));
  const canViewSession = surface !== 'home' && (canViewSubmittedSession || matchingActive);
  const sessionKeepsCartridgeSave = matchingActive
    ? active.session === 'record_local_save'
    : (localLaunch?.keepsCartridgeSave ?? keepLocalSave);
  const ownPending = localLaunchId !== undefined || matchingActive;
  const pending = submitting || nativeBusy;
  const directWindow = windows && surface !== 'home';
  const retroArchWindow = useRetroArchWindow(
    clientId,
    service,
    directWindow && ownPending && pageGameId !== undefined
      ? { copyId, sourceSha256, pageGameId }
      : null,
    localLaunchId,
  );
  // The details keep the latest outcome alive after the launch observer unmounts.
  const outcome = useQuery<RetroArchPlayOutcome | null>({
    queryKey: outcomeKey,
    queryFn: skipToken,
  });
  const history = useInfiniteQuery({
    queryKey: historyKey,
    queryFn: hasSaveScope
      ? ({ pageParam }) => service.readHistory(copyId, sourceSha256, pageGameId, raHash, pageParam)
      : skipToken,
    initialPageParam: null as string | null,
    getNextPageParam: (page) => page.nextBefore,
    enabled: (saveHistoryOpen || keepLocalSave) && hasSaveScope,
    networkMode: 'always',
    retry: false,
  });
  const checkpoint = useQuery({
    queryKey: checkpointKey,
    queryFn: hasCheckpointScope
      ? () =>
          service.readCheckpoint(
            copyId,
            sourceSha256,
            pageGameId,
            raHash,
            system,
            ...checkpointSelection,
          )
      : skipToken,
    networkMode: 'always',
    retry: false,
  });
  const launch = useMutation({
    mutationKey,
    mutationFn: async ({ command }: LaunchRequest) => {
      await queryClient.cancelQueries({ queryKey: retroArchActivityKey(clientId), exact: true });
      return service.play(command);
    },
    networkMode: 'always',
    onSuccess: async (result) => {
      const setup = { queryKey: savedOptions.queryKey, exact: true };
      if (result.state === 'setup_changed') {
        await queryClient.invalidateQueries(setup);
      } else if (result.state === 'setup_required') {
        await queryClient.cancelQueries(setup);
        queryClient.setQueryData(savedOptions.queryKey, null);
      }
    },
    onSettled: async (result, error, request) => {
      if (sessionNavigation.current?.request === request) sessionNavigation.current = null;
      const { session, expectedOwnerGameId: ownerGameId, requireUnowned } = request.command;
      queryClient.setQueryData<RetroArchPlayOutcome>(request.outcomeKey, {
        result,
        error,
        session,
      });
      const copyRefused = retroArchCopyRefused(result, error);
      onCopyRecoveryChange?.(copyRefused ? request.playTarget : null);
      if (copyRefused && (ownerGameId != null || requireUnowned)) {
        const checks = [
          { queryKey: [...applicationKeys.raCopyChecks(clientId), copyId] },
          ...(ownerGameId == null
            ? []
            : [
                {
                  queryKey: [...applicationKeys.raGamePlayTargets(clientId), ownerGameId],
                  exact: true,
                },
              ]),
        ];
        await Promise.all(checks.map((query) => queryClient.cancelQueries(query)));
        await Promise.all(checks.map((query) => queryClient.invalidateQueries(query)));
      }
      if (result?.state === 'process_exited' && result.receipt.saveCapture?.state === 'failed') {
        const retained = { queryKey: recoveryKey, exact: true };
        void queryClient
          .cancelQueries(retained)
          .then(() => queryClient.invalidateQueries(retained));
      }
      if (result?.state === 'process_exited' && result.receipt.saveCapture?.state === 'stored') {
        const savedHistory = { queryKey: historyKey, exact: true };
        void queryClient
          .cancelQueries(savedHistory)
          .then(() => queryClient.invalidateQueries(savedHistory));
      }
      if (
        result?.state === 'process_exited' &&
        result.receipt.checkpointCapture?.state === 'failed' &&
        result.receipt.checkpointCapture.retainedFile
      ) {
        const retained = { queryKey: checkpointRecoveryKey, exact: true };
        void queryClient
          .cancelQueries(retained)
          .then(() => queryClient.invalidateQueries(retained));
      }
      const checkpointStored =
        result?.state === 'process_exited' && result.receipt.checkpointCapture?.state === 'stored';
      if (checkpointStored) setKeepCheckpoint(false);
      if (
        checkpointStored ||
        (result?.state === 'process_exited' && result.receipt.saveCapture?.state === 'stored')
      ) {
        void refreshSaveHistory(queryClient, clientId);
      }
      if (
        checkpointStored ||
        (session === 'record_checkpoint' &&
          error instanceof ApplicationError &&
          error.code === 'invalid_save_snapshot')
      ) {
        const savedCheckpoint = { queryKey: request.checkpointPrefix };
        await queryClient.cancelQueries(savedCheckpoint);
        await queryClient.invalidateQueries(savedCheckpoint);
      }
      if (result?.state === 'process_exited' || result?.state === 'interrupted') {
        const targets = { queryKey: applicationKeys.raGamePlayTargets(clientId) };
        await queryClient.cancelQueries(targets);
        await Promise.all([
          queryClient.invalidateQueries(targets),
          refreshRecentRetroArchPlay(queryClient, clientId),
        ]);
      } else if ((homeColor || (surface === 'home' && rawCartridge)) && copyRefused) {
        await refreshRecentRetroArchPlay(queryClient, clientId);
      }
    },
  });
  const play = ownPending ? undefined : outcome.data;
  const refusedSave =
    play?.error instanceof ApplicationError && play.error.code === 'invalid_save_snapshot';
  const receipt = play?.result?.state === 'process_exited' ? play.result.receipt : null;
  const observation = receipt?.observation;
  const displayServerReported =
    observation?.windowsDisplayServerReported ?? observation?.linuxX11DisplayServerReported;
  const capture = receipt?.saveCapture;
  const reportedPath = capture?.state === 'failed' ? capture.retainedFile : null;
  const checkpointCapture = receipt?.checkpointCapture;
  const reportedCheckpoint =
    checkpointCapture?.state === 'failed' ? checkpointCapture.retainedFile : null;
  const canExportCheckpoint = surface !== 'home' && (!gameBoyColor || surface === 'library');
  const setupRequired = saved.data === null;
  const reviewChangedSetup = play?.result?.state === 'setup_changed';
  const needsCopyCheck = rawCartridge
    ? retroArchCopyRefused(play?.result, play?.error ?? null)
    : surface !== 'library' &&
      (expectedOwnerGameId !== undefined || homeColor) &&
      launch.variables?.command.expectedOwnerGameId === (expectedOwnerGameId ?? null) &&
      retroArchCopyRefused(launch.data, launch.error);
  const canReviewSave = reviewingCartridgeSave
    ? hasSaveScope
    : reviewedCheckpointId !== undefined && hasCheckpointScope;
  // Cartridge records use the listing and hash. The native launch checks the current game owner separately.
  const recordedOwner = reviewingCartridgeSave ? null : (expectedOwnerGameId ?? null);
  const currentSaveContext =
    !reviewedContext ||
    (canReviewSave &&
      reviewedSave?.copyId === copyId &&
      reviewedSave.copySha256 === sourceSha256 &&
      reviewedContext.systemId === saveReview?.checkedSystemId &&
      reviewedContext.pageGameId === pageGameId &&
      reviewedContext.raHash === raHash &&
      (reviewedContext.ownerGameId ?? null) === recordedOwner &&
      (!reviewedContext.handoff || reviewedContext.handoff.owningGameId === expectedOwnerGameId) &&
      reviewedContext.accountObserved == null &&
      reviewedContext.modeObserved == null);
  const canStart =
    allowStart &&
    currentSaveContext &&
    !needsCopyCheck &&
    (!needsListingCapture || listingCaptureSha256 !== undefined);
  const pagedSaves = history.data?.pages.flatMap((page) => page.snapshots) ?? [];
  const reviewedCartridgeSave = reviewingCartridgeSave && currentSaveContext ? reviewedSave : null;
  const selectedReviewedSave =
    reviewedCartridgeSave?.id === snapshotId ? reviewedCartridgeSave : null;
  const snapshots = reviewedCartridgeSave
    ? [reviewedCartridgeSave, ...pagedSaves.filter(({ id }) => id !== reviewedCartridgeSave.id)]
    : pagedSaves;
  const selectedSave = snapshots.find((snapshot) => snapshot.id === snapshotId);
  const hasSelection = keepLocalSave && snapshotId !== '';
  const unavailableSelection = snapshotId !== '' && !selectedSave;
  const selectionNeedsOlderPage = unavailableSelection && history.hasNextPage;
  const checkpointMatchesOwner =
    expectedOwnerGameId === undefined ||
    (checkpoint.data?.context?.ownerGameId ?? null) === expectedOwnerGameId;
  const selectedCheckpointUnavailable =
    reviewedCheckpointId !== undefined &&
    checkpoint.isSuccess &&
    (checkpoint.data?.id !== reviewedCheckpointId ||
      checkpoint.data?.sha256 !== reviewedSave?.sha256);
  const resumePoint =
    hasCheckpointScope &&
    !keepLocalSave &&
    !checkpoint.isError &&
    checkpointMatchesOwner &&
    !selectedCheckpointUnavailable
      ? checkpoint.data
      : null;
  const reviewCheckpoint =
    hasCheckpointScope && !keepLocalSave && (checkpoint.isError || selectedCheckpointUnavailable);
  const shouldKeepCheckpoint = !keepLocalSave && !resumePoint && keepCheckpoint;
  const showHistory = saveHistoryOpen && hasSaveScope;
  const matchesSelectedSave = (
    request: typeof exportSave.variables | typeof compareSave.variables,
  ) =>
    request?.[0] === copyId &&
    request[1] === sourceSha256 &&
    request[2] === pageGameId &&
    request[3] === raHash &&
    request[4] === selectedSave?.id;
  const sameExport = matchesSelectedSave(exportSave.variables);
  const sameReceipt = matchesSelectedSave(exportSaveReceipt.variables);
  const sameComparison = matchesSelectedSave(compareSave.variables);
  const canExportReceipt =
    surface === 'library' &&
    sameExport &&
    exportSave.data &&
    exportSave.data.snapshotId === selectedSave?.id;
  const windowMessage =
    retroArchWindow.canReturn || !windows || (surface === 'home' && matchingActive)
      ? 'Close the RetroArch window when you finish playing.'
      : (retroArchWindow.readError ?? 'Waiting for RetroArch.');
  const activityWarning =
    current.isError && nativeBusy
      ? 'Could not check the current session. Open Session to check again.'
      : null;
  const feedback = ownPending
    ? (retroArchWindow.feedback ?? activityWarning ?? windowMessage)
    : pending
      ? (activityWarning ?? 'Another RetroArch session is in progress.')
      : expectedOwnerGameId !== undefined &&
          play?.error instanceof ApplicationError &&
          play.error.code === 'library_changed'
        ? 'The copy or its saved game match changed.'
        : play?.error
          ? errorMessage(play.error)
          : play?.result
            ? playFeedback(play.result)
            : null;

  const primaryAction = useRef<HTMLButtonElement>(null);
  const returnFromReview = useRef<HTMLElement | null>(null);
  const sessionLinkRef = useCallback((link: HTMLAnchorElement | null) => {
    if (!link) return;
    return () => {
      if (document.activeElement === link) primaryAction.current?.focus();
    };
  }, []);
  const primaryDisabled = retroArchWindow.canReturn
    ? retroArchWindow.returning
    : !canStart ||
      pending ||
      !saved.data ||
      pageGameId === undefined ||
      (hasCheckpointScope && !keepLocalSave && checkpoint.isFetching) ||
      (hasSelection && (unavailableSelection || (!selectedReviewedSave && history.isRefetchError)));
  useLayoutEffect(() => {
    if (!primaryDisabled && primaryAction.current) onPrimaryAction?.(primaryAction.current);
  }, [onPrimaryAction, primaryDisabled]);

  useEffect(() => {
    const pending = sessionNavigation.current;
    if (!pending || launch.variables !== pending.request) return;
    if (!launch.isPending || router.history.location !== pending.origin) {
      sessionNavigation.current = null;
      return;
    }
    if (current.isError || !active) return;
    const { command, playTarget } = pending.request;
    // Core checks the reviewed setup before it reports a running request with canonical paths.
    if (
      !sameRetroArchPlayTarget(activeRetroArchTarget(active), playTarget ?? undefined) ||
      active.session !== command.session ||
      active.inputSnapshotId !== command.inputSnapshotId ||
      (command.expectedOwnerGameId !== null &&
        active.ownerGameId !== command.expectedOwnerGameId) ||
      (command.requireUnowned && active.ownerGameId !== null)
    )
      return;

    sessionNavigation.current = null;
    onViewSession?.();
    void router.navigate({ to: '/session', state: { retroArchLaunchOrigin: surface } });
  }, [active, current.isError, launch.isPending, launch.variables, onViewSession, router, surface]);

  function submitLaunch(request: LaunchRequest) {
    sessionNavigation.current = { origin: router.history.location, request };
    launch.mutate(request);
  }

  function canSubmitPlay() {
    return (
      canStart &&
      !nativeBusy &&
      !isFileCheckPending?.() &&
      !queryClient.isMutating({ mutationKey: playKey })
    );
  }

  function startPlay(fromCheckpoint: boolean) {
    if (!canSubmitPlay() || pageGameId === undefined || !saved.data) {
      return;
    }
    const id = fromCheckpoint ? resumePoint?.id : null;
    if (fromCheckpoint && !id) return;
    const session = keepLocalSave
      ? 'record_local_save'
      : id || keepCheckpoint
        ? 'record_checkpoint'
        : 'temporary_play';
    const reviewedSnapshot =
      fromCheckpoint && id === reviewedCheckpointId
        ? resumePoint
        : hasSelection
          ? selectedSave
          : null;
    const request: LaunchRequest = {
      command: {
        copyId,
        sourceSha256,
        pageGameId,
        system,
        session,
        inputSnapshotId: id ?? (hasSelection ? snapshotId : null),
        expectedOwnerGameId: expectedOwnerGameId ?? null,
        requireUnowned: expectedOwnerGameId === null,
        ...(reviewedSnapshot && { reviewedSnapshotSha256: reviewedSnapshot.sha256 }),
        rawListingCaptureSha256: listingCaptureSha256 ?? null,
        reviewedSetup: { executable: saved.data.executable, core: saved.data.core },
      },
      fileName,
      savedStartAt:
        (fromCheckpoint
          ? resumePoint?.capturedAt
          : hasSelection
            ? selectedSave?.capturedAt
            : undefined) ?? null,
      checkpointPrefix,
      outcomeKey,
      playTarget: playTarget ?? null,
    };
    if (fromCheckpoint && reviewedCheckpointId === undefined && !reviewChangedSetup) {
      submitLaunch(request);
    } else {
      returnFromReview.current =
        document.activeElement instanceof HTMLElement ? document.activeElement : null;
      setReview(request);
    }
  }

  function reviewInputsChanged(command: PlayCommand) {
    return (
      !canStart ||
      command.copyId !== copyId ||
      command.sourceSha256 !== sourceSha256 ||
      command.pageGameId !== pageGameId ||
      command.system !== system ||
      command.rawListingCaptureSha256 !== (listingCaptureSha256 ?? null) ||
      command.expectedOwnerGameId !== (expectedOwnerGameId ?? null) ||
      command.requireUnowned !== (expectedOwnerGameId === null) ||
      command.reviewedSetup.executable !== saved.data?.executable ||
      command.reviewedSetup.core !== saved.data?.core
    );
  }
  const reviewChanged = review !== null && reviewInputsChanged(review.command);

  return (
    <section className="ra-play">
      {surface === 'library' && <h5>RetroArch play</h5>}
      <p>
        {(gameBoyColor || rawCartridge || !windows) &&
          !sessionKeepsCartridgeSave &&
          'Cartridge saves from this session are temporary. '}
        RetroAchievements tracking is turned off for this session.
      </p>
      {canKeepCartridgeSave && (
        <label className="ra-save-choice">
          <input
            type="checkbox"
            checked={sessionKeepsCartridgeSave}
            disabled={pending}
            onChange={(event) => {
              const keep = event.currentTarget.checked;
              setKeepLocalSave(keep);
              setSnapshotId('');
              if (keep) {
                setSaveHistoryOpen(true);
                setCheckpointOpen(false);
              }
            }}
          />
          Keep a new cartridge save
        </label>
      )}
      <Button
        ref={primaryAction}
        type="button"
        size="sm"
        disabled={primaryDisabled}
        focusableWhenDisabled
        onClick={() => {
          if (retroArchWindow.canReturn) {
            retroArchWindow.returnToWindow();
            return;
          }
          if (reviewCheckpoint) {
            const details = checkpointDetails.current;
            if (details) {
              details.open = true;
              details.querySelector('summary')?.focus();
            }
            return;
          }
          startPlay(resumePoint != null);
        }}
      >
        {retroArchWindow.canReturn
          ? 'Return to session'
          : hasSelection
            ? 'Play from selected save'
            : keepLocalSave
              ? 'Play and keep a save'
              : reviewCheckpoint
                ? 'Review checkpoint'
                : resumePoint
                  ? reviewedCheckpointId
                    ? 'Play from selected checkpoint'
                    : reviewChangedSetup
                      ? 'Review launch'
                      : 'Continue playing'
                  : shouldKeepCheckpoint
                    ? 'Play and keep a checkpoint'
                    : hasCheckpointScope && checkpoint.isPending
                      ? 'Opening saved checkpoint…'
                      : (rawCartridge && surface !== 'library') ||
                          (!gameBoyColor && !rawCartridge && surface !== 'library' && windows) ||
                          gameBoy
                        ? 'Play'
                        : 'Play temporarily'}
      </Button>
      <LaunchReviewSheet
        open={review !== null}
        title="Review RetroArch launch"
        description="Your original game and saves stay in their folders."
        startLabel="Start RetroArch"
        startDisabled={reviewChanged || primaryDisabled}
        finalFocus={() =>
          returnFromReview.current?.isConnected ? returnFromReview.current : primaryAction.current
        }
        status={reviewChanged ? 'The launch details changed. Open the review again.' : undefined}
        onDismiss={() => {
          confirmedReview.current = null;
          setReview(null);
        }}
        onClosed={() => {
          const confirmed = confirmedReview.current;
          if (!confirmed) return;
          confirmedReview.current = null;
          if (reviewInputsChanged(confirmed.command)) {
            setReview(confirmed);
          } else if (canSubmitPlay()) {
            submitLaunch(confirmed);
          }
        }}
        onStart={() => {
          if (!review || reviewChanged || primaryDisabled || !canSubmitPlay()) return;
          confirmedReview.current = review;
          setReview(null);
        }}
      >
        {review && (
          <RetroArchRequestDetails
            fileName={review.fileName}
            copyId={review.command.copyId}
            sourceSha256={review.command.sourceSha256}
            pageGameId={review.command.pageGameId}
            session={review.command.session}
            inputSnapshotId={review.command.inputSnapshotId ?? null}
            savedStartAt={review.savedStartAt}
            setup={review.command.reviewedSetup}
          />
        )}
      </LaunchReviewSheet>
      {canViewSession && (
        <Link ref={sessionLinkRef} className="text-button" to="/session" onClick={onViewSession}>
          View current session
        </Link>
      )}
      {hasSaveScope && (
        <details
          open={saveHistoryOpen}
          onToggle={(event) => setSaveHistoryOpen(event.currentTarget.open)}
        >
          <summary>Cartridge saves</summary>
          {showHistory && (
            <div className="ra-save-history">
              <label htmlFor={inputId}>{keepLocalSave ? 'Start with' : 'Cartridge save'}</label>
              <NativeSelect
                ref={snapshotSelect}
                id={inputId}
                value={snapshotId}
                disabled={pending || saveFileBusy}
                aria-invalid={unavailableSelection || undefined}
                aria-describedby={unavailableSelection ? `${inputId}-error` : undefined}
                onChange={(event) => setSnapshotId(event.currentTarget.value)}
              >
                <option value="">{keepLocalSave ? 'A fresh game' : 'Choose a save'}</option>
                {unavailableSelection && (
                  <option value={snapshotId} disabled>
                    {selectionNeedsOlderPage
                      ? 'Check older saves for the selection'
                      : 'Selected save unavailable'}
                  </option>
                )}
                {snapshots.length > 0 && (
                  <optgroup label="Cartridge saves">
                    {snapshots.map((snapshot) => (
                      <option key={snapshot.id} value={snapshot.id}>
                        {snapshot.context?.handoff ? 'Received save · ' : ''}
                        {formatDate(snapshot.capturedAt, 'medium')}
                      </option>
                    ))}
                  </optgroup>
                )}
              </NativeSelect>
              {(history.hasNextPage || (history.data?.pages.length ?? 0) > 1) && (
                <Button
                  type="button"
                  variant="link"
                  size="sm"
                  disabled={pending || history.isFetching || !history.hasNextPage}
                  focusableWhenDisabled
                  onClick={() => void history.fetchNextPage()}
                >
                  Show older saves
                </Button>
              )}
              {history.isError && !history.isFetchNextPageError && (
                <Button
                  type="button"
                  size="sm"
                  variant="link"
                  onClick={() => {
                    snapshotSelect.current?.focus();
                    void history.refetch();
                  }}
                >
                  Reload saves
                </Button>
              )}
              <Button
                type="button"
                variant="secondary"
                size="sm"
                disabled={pending || saveFileBusy || !selectedSave || history.isRefetchError}
                focusableWhenDisabled
                onClick={() => {
                  if (!selectedSave || queryClient.isMutating({ mutationKey: saveFileKey })) return;
                  exportSaveReceipt.reset();
                  exportSave.mutate([
                    copyId,
                    sourceSha256,
                    pageGameId,
                    raHash,
                    selectedSave.id,
                    selectedSave.fileName,
                  ]);
                }}
              >
                Export selected save
              </Button>
              {canExportReceipt && (
                <Button
                  type="button"
                  variant="secondary"
                  size="sm"
                  disabled={pending || saveFileBusy || history.isRefetchError}
                  focusableWhenDisabled
                  onClick={() => {
                    if (!selectedSave || queryClient.isMutating({ mutationKey: saveFileKey }))
                      return;
                    exportSaveReceipt.mutate([
                      copyId,
                      sourceSha256,
                      pageGameId,
                      raHash,
                      selectedSave.id,
                    ]);
                  }}
                >
                  Export save handoff receipt
                </Button>
              )}
              {surface === 'library' && (
                <Button
                  type="button"
                  variant="secondary"
                  size="sm"
                  disabled={pending || saveFileBusy || !selectedSave || history.isRefetchError}
                  focusableWhenDisabled
                  onClick={() => {
                    if (!selectedSave || queryClient.isMutating({ mutationKey: saveFileKey }))
                      return;
                    compareSave.mutate([copyId, sourceSha256, pageGameId, raHash, selectedSave.id]);
                  }}
                >
                  Compare with a local save
                </Button>
              )}
              <div role="status">
                {sameExport && exportSave.isPending && <p>Exporting cartridge save…</p>}
                {sameExport && exportSave.isError && (
                  <p>
                    {exportSave.error instanceof ApplicationError &&
                    exportSave.error.code === 'backup_destination_in_use'
                      ? 'Choose a new file. The selected destination is in use.'
                      : errorMessage(exportSave.error)}
                  </p>
                )}
                {sameExport && exportSave.data && (
                  <p>
                    Saved to {displayPath(exportSave.data.output)}.
                    {exportSave.data.directorySyncError && ' Could not confirm the folder update.'}
                  </p>
                )}
                {sameReceipt && exportSaveReceipt.isPending && <p>Exporting save receipt…</p>}
                {sameReceipt && exportSaveReceipt.isError && (
                  <p>
                    {exportSaveReceipt.error instanceof ApplicationError &&
                    exportSaveReceipt.error.code === 'backup_destination_in_use'
                      ? 'Choose a new file. The selected destination is in use.'
                      : errorMessage(exportSaveReceipt.error)}
                  </p>
                )}
                {sameReceipt && exportSaveReceipt.data && (
                  <p>
                    Saved receipt to {displayPath(exportSaveReceipt.data.output)}.
                    {exportSaveReceipt.data.directorySyncError &&
                      ' Could not confirm the folder update.'}
                  </p>
                )}
                {sameComparison && compareSave.isPending && <p>Opening the local save…</p>}
                {sameComparison && compareSave.isError && <p>{errorMessage(compareSave.error)}</p>}
                {sameComparison && compareSave.data && (
                  <p>
                    {folderName(compareSave.data.source)}{' '}
                    {compareSave.data.result.bytesMatch
                      ? 'matches the selected save byte for byte.'
                      : 'has different bytes from the selected save.'}
                  </p>
                )}
              </div>
            </div>
          )}
          {showHistory &&
            surface === 'library' &&
            pageGameId !== undefined &&
            typeof expectedOwnerGameId === 'number' &&
            application.cartridgeSaveHandoff && (
              <ReceiveCartridgeSave
                key={`${copyId}:${sourceSha256}:${pageGameId}`}
                client={application.cartridgeSaveHandoff}
                scope={{ copyId, sourceSha256, pageGameId }}
                fileName={fileName}
                mutationKey={saveFileKey}
                disabled={pending || !canStart}
                onKept={async () => {
                  await queryClient.cancelQueries({ queryKey: historyKey, exact: true });
                  await Promise.all([
                    queryClient.invalidateQueries({ queryKey: historyKey, exact: true }),
                    refreshSaveHistory(queryClient, clientId),
                  ]);
                }}
              />
            )}
        </details>
      )}
      {(hasCheckpointScope || canExportCheckpoint) && !keepLocalSave && (
        <details
          ref={checkpointDetails}
          open={checkpointOpen}
          onToggle={(event) => setCheckpointOpen(event.currentTarget.open)}
        >
          <summary>Checkpoint</summary>
          <div className="ra-save-history">
            {resumePoint && <p>Checkpoint saved {formatDate(resumePoint.capturedAt)}.</p>}
            {(resumePoint || reviewCheckpoint) && (
              <Button
                type="button"
                size="sm"
                variant="secondary"
                disabled={!canStart || pending || !saved.data}
                focusableWhenDisabled
                onClick={() => startPlay(false)}
              >
                Play from start
              </Button>
            )}
            {checkpoint.isError && (
              <Button
                type="button"
                size="sm"
                variant="secondary"
                disabled={pending || checkpoint.isFetching}
                focusableWhenDisabled
                onClick={() => {
                  checkpointDetails.current?.querySelector('summary')?.focus();
                  void checkpoint.refetch();
                }}
              >
                Retry checkpoint
              </Button>
            )}
            {hasCheckpointScope && (
              <label className="ra-save-choice">
                <input
                  type="checkbox"
                  checked={keepCheckpoint}
                  disabled={pending}
                  onChange={(event) => setKeepCheckpoint(event.currentTarget.checked)}
                />
                {resumePoint || reviewCheckpoint
                  ? 'Keep a new checkpoint when starting over'
                  : 'Keep a checkpoint to continue later'}
              </label>
            )}
            {canExportCheckpoint && (
              <RetroArchRecoveryFiles
                service={service}
                copyId={copyId}
                sourceSha256={sourceSha256}
                kind="checkpoint"
                queryKey={checkpointRecoveryKey}
                playKey={playKey}
                saveFileKey={saveFileKey}
                active={checkpointOpen}
                reportedPath={reportedCheckpoint}
                allowExport
                exportDisabled={pending || saveFileBusy}
                onKept={
                  surface === 'library' && hasCheckpointScope
                    ? async () => {
                        const scope = { queryKey: checkpointPrefix };
                        await queryClient.cancelQueries(scope);
                        await Promise.all([
                          queryClient.invalidateQueries(scope),
                          refreshSaveHistory(queryClient, clientId),
                        ]);
                      }
                    : undefined
                }
              />
            )}
          </div>
        </details>
      )}
      <div role="status">
        {feedback && <p>{feedback}</p>}
        {canExportCheckpoint && !keepLocalSave && reportedCheckpoint && !checkpointOpen && (
          <p>Open Checkpoint to export the recovery file.</p>
        )}
        {reviewedContext && !currentSaveContext && pageGameId !== undefined && (
          <p>This save’s recorded game or session differs from the current copy check.</p>
        )}
        {reviewCheckpoint && (
          <p>
            {selectedCheckpointUnavailable
              ? 'The selected checkpoint could not be verified.'
              : 'The saved checkpoint could not be verified. Open Checkpoint to retry.'}
            {canStart && saved.data && ' You can play from the start.'}
          </p>
        )}
        {!reviewCheckpoint &&
          refusedSave &&
          (play?.session === 'record_checkpoint' || hasSelection) && (
            <p>
              {play?.session === 'record_checkpoint'
                ? 'Open Checkpoint to play from the start.'
                : 'Choose another cartridge save or start a fresh game.'}
            </p>
          )}
        {saved.isPending && <p>Opening saved emulator setup…</p>}
        {saved.isError && !saved.data && <p>{errorMessage(saved.error)}</p>}
        {(pageGameId === undefined || (rawCartridge && !listingCaptureSha256)) && (
          <p>Check this file for a single matching public listing.</p>
        )}
        {receipt?.cleanupWarning && <p>Some session files could not be cleaned up.</p>}
        {showHistory && history.isPending && <p>Opening cartridge saves…</p>}
        {showHistory && history.isError && (
          <p>
            {history.isFetchNextPageError
              ? 'Couldn’t load older saves. Try again.'
              : 'Couldn’t open cartridge saves.'}
          </p>
        )}
        {(showHistory || hasSelection) && unavailableSelection && (
          <p id={`${inputId}-error`}>
            {selectionNeedsOlderPage
              ? 'Show older saves to check for your selection.'
              : keepLocalSave
                ? 'Choose another save or start a fresh game.'
                : 'Choose another save.'}
          </p>
        )}
        {showHistory && history.isSuccess && !history.hasNextPage && snapshots.length === 0 && (
          <p>No cartridge saves for this copy yet.</p>
        )}
      </div>
      {needsCopyCheck && (!rawCartridge || surface !== 'library') && (
        <Link
          ref={primaryDisabled ? onPrimaryAction : undefined}
          to="/library"
          search={{ q: fileName }}
          state={{ librarySelectedCopy: { id: copyId, sha256: sourceSha256 } }}
          className="text-button"
        >
          Check file in Library
        </Link>
      )}
      {(setupRequired ||
        (saved.isError && !saved.data) ||
        (play?.error && !refusedSave && !needsCopyCheck)) && (
        <Link
          ref={primaryDisabled ? onPrimaryAction : undefined}
          to="/emulators"
          search={system === 'nes_famicom' ? {} : { system }}
          className="text-button"
        >
          {setupRequired
            ? system === 'game_boy'
              ? 'Set up Gambatte'
              : superNintendo
                ? 'Set up Snes9x'
                : gameBoyAdvance
                  ? 'Set up mGBA'
                  : 'Set up RetroArch'
            : 'Review RetroArch setup'}
        </Link>
      )}
      {receipt && observation && (
        <details className="ra-session-receipt">
          <summary>Session details</summary>
          {receipt.playRecordWarning && (
            <p>Could not save the local play record. {receipt.playRecordWarning}</p>
          )}
          {observation.logTruncated && <p>RetroArch’s log was incomplete.</p>}
          {observation.differentContentLoadReported &&
            (observation.coreInitializationReported || observation.contentRunReported) && (
              <p>The reported activity may belong to a different cartridge.</p>
            )}
          <dl className="detail-facts">
            <div>
              <dt>RetroArch version</dt>
              <dd>{observation.retroarchVersion ?? 'Not reported'}</dd>
            </div>
            <div>
              <dt>Cartridge load</dt>
              <dd>
                {observation.differentContentLoadReported
                  ? 'Different cartridge reported'
                  : observation.contentLoadReported
                    ? 'Selected cartridge reported'
                    : 'Not reported'}
              </dd>
            </div>
            <div>
              <dt>Core initialization</dt>
              <dd>{observation.coreInitializationReported ? 'Reported' : 'Not reported'}</dd>
            </div>
            {typeof displayServerReported === 'boolean' && (
              <div>
                <dt>Window display server</dt>
                <dd>
                  {displayServerReported
                    ? observation.windowsDisplayServerReported
                      ? 'Win32 reported'
                      : 'X11 reported'
                    : 'Not reported'}
                </dd>
              </div>
            )}
            <div>
              <dt>Content execution</dt>
              <dd>{observation.contentRunReported ? 'Reported' : 'Not reported'}</dd>
            </div>
            <div>
              <dt>Exit code</dt>
              <dd>{receipt.exitCode ?? 'Not reported'}</dd>
            </div>
            <div>
              <dt>Public listing page</dt>
              <dd>{receipt.pageGameId}</dd>
            </div>
            <div>
              <dt>RetroAchievements hash</dt>
              <dd className="fingerprint">{receipt.raHash}</dd>
            </div>
            <div>
              <dt>Prepared cartridge fingerprint</dt>
              <dd className="fingerprint">{receipt.contentSha256}</dd>
            </div>
            {capture?.state === 'stored' && (
              <div>
                <dt>Save snapshot</dt>
                <dd className="fingerprint">{capture.snapshot.id}</dd>
              </div>
            )}
            {!windows && reportedPath && (
              <div>
                <dt>Cartridge save recovery file</dt>
                <dd className="path-text">{displayPath(reportedPath)}</dd>
              </div>
            )}
            {receipt.inputSnapshotId && (
              <div>
                <dt>
                  {receipt.session === 'record_checkpoint'
                    ? 'Checkpoint supplied to RetroArch'
                    : 'Save supplied to RetroArch'}
                </dt>
                <dd className="fingerprint">{receipt.inputSnapshotId}</dd>
              </div>
            )}
            {typeof receipt.checkpointLoadConfirmed === 'boolean' && (
              <div>
                <dt>Checkpoint load</dt>
                <dd>
                  {receipt.checkpointLoadConfirmed ? 'Confirmed by RetroArch' : 'Not confirmed'}
                </dd>
              </div>
            )}
            {receipt.checkpointCapture?.state === 'stored' && (
              <div>
                <dt>Saved checkpoint</dt>
                <dd className="fingerprint">{receipt.checkpointCapture.snapshot.id}</dd>
              </div>
            )}
            {reportedCheckpoint && (
              <div>
                <dt>Checkpoint recovery file</dt>
                <dd className="path-text">{displayPath(reportedCheckpoint)}</dd>
              </div>
            )}
          </dl>
        </details>
      )}
      {!rawCartridge &&
        (windows || surface === 'library') &&
        (!gameBoyColor ||
          (windows && surface === 'library') ||
          (canKeepCartridgeSave && (keepLocalSave || reportedPath))) && (
          <RetroArchRecoveryFiles
            service={service}
            copyId={copyId}
            sourceSha256={sourceSha256}
            kind="cartridge_save"
            queryKey={recoveryKey}
            playKey={playKey}
            saveFileKey={saveFileKey}
            reportedPath={reportedPath}
            allowExport={surface === 'library'}
            exportDisabled={pending || saveFileBusy}
            onKept={
              surface === 'library'
                ? async () => {
                    const scope = { queryKey: historyKey, exact: true };
                    await queryClient.cancelQueries(scope);
                    await Promise.all([
                      queryClient.invalidateQueries(scope),
                      refreshSaveHistory(queryClient, clientId),
                    ]);
                  }
                : undefined
            }
          />
        )}
    </section>
  );
}

function playFeedback(result: PlayResult): string | null {
  switch (result.state) {
    case 'unsupported_platform':
      return 'This RetroArch session is unavailable on this device.';
    case 'setup_required':
      return null;
    case 'setup_changed':
      return 'RetroArch setup changed. Review the launch again.';
    case 'already_running':
      return 'Another RetroArch session is in progress.';
    case 'copy_rejected':
      return 'The selected copy could not be verified. Check the file again before playing.';
    case 'listing_unverified':
      return 'The public listing could not be confirmed. Check the file again before playing.';
    case 'staging_refused':
      return 'Couldn’t prepare the temporary cartridge. Try again.';
    case 'process_exited': {
      const capture = result.receipt.saveCapture;
      if (!result.completed) return 'RetroArch closed before RAbbitDen could confirm play.';
      if (result.receipt.checkpointLoadConfirmed === false) {
        return 'RetroArch did not confirm loading the checkpoint. The saved checkpoint is still available.';
      }
      const checkpoint = result.receipt.checkpointCapture;
      if (checkpoint?.state === 'stored') return 'Saved a checkpoint for this game.';
      if (checkpoint?.state === 'failed') {
        return checkpoint.retainedFile
          ? 'Could not store the checkpoint. The app kept a recovery file.'
          : 'Could not store the checkpoint in the workspace.';
      }
      if (checkpoint)
        return 'RetroArch played the game. The app could not verify a new checkpoint.';
      if (capture?.state === 'stored') return 'Saved a new cartridge snapshot.';
      if (capture?.state === 'no_save_reported')
        return 'RetroArch ran the cartridge. No save was reported.';
      if (capture?.state === 'failed') {
        return capture.retainedFile
          ? 'Couldn’t store the save in the workspace. A recovery file was kept.'
          : 'Couldn’t store the save in the workspace.';
      }
      return 'RetroArch ran the selected cartridge and closed.';
    }
    case 'interrupted':
      return 'RetroArch play was interrupted.';
    case 'timed_out':
      return 'RetroArch did not finish initializing.';
  }
}
