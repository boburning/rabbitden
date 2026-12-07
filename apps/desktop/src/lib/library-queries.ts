import type {
  Capabilities,
  LibraryEntry,
  LibraryOverview,
  LibraryPageRequest,
  LibraryRoot,
  RaGameOwnership,
  RootRebindReview,
  ScanIssuePageRequest,
  ScanJob,
  ScanJobPageRequest,
} from '@rabbitden/contracts';
import {
  matchQuery,
  mutationOptions,
  queryOptions,
  skipToken,
  useIsFetching,
  useIsMutating,
  useMutation,
  useMutationState,
  useQuery,
  useQueryClient,
} from '@tanstack/react-query';
import type { QueryClient, QueryFilters } from '@tanstack/react-query';
import { useEffect, useMemo, useRef } from 'react';

import type { ApplicationClient } from './application-client';
import { ApplicationError, errorMessage } from './errors';
import { emptyOverview } from './library-state';

export const applicationKeys = {
  all: (clientId: string) => ['application', clientId] as const,
  library: (clientId: string) => [...applicationKeys.all(clientId), 'library'] as const,
  recentRetroArchPlay: (clientId: string) =>
    [...applicationKeys.all(clientId), 'recent-retroarch-play'] as const,
  overview: (clientId: string) => [...applicationKeys.library(clientId), 'overview'] as const,
  preparedOpenOverview: (clientId: string) =>
    [...applicationKeys.all(clientId), 'prepared-open-overview'] as const,
  pages: (clientId: string) => [...applicationKeys.library(clientId), 'page'] as const,
  saveHistory: (clientId: string) =>
    [...applicationKeys.library(clientId), 'save-history'] as const,
  manualSaveSnapshots: (clientId: string, copyId: string) =>
    [...applicationKeys.library(clientId), 'manual-save-snapshots', copyId] as const,
  preparedCopyHistory: (clientId: string, copyId: string) =>
    [...applicationKeys.library(clientId), 'prepared-copy-history', copyId] as const,
  page: (clientId: string, request: LibraryPageRequest, revision: string) =>
    [...applicationKeys.pages(clientId), request, revision] as const,
  savedLibraryGames: (clientId: string) =>
    [...applicationKeys.library(clientId), 'saved-library-games'] as const,
  manualShelves: (clientId: string) =>
    [...applicationKeys.savedLibraryGames(clientId), 'manual-shelves'] as const,
  smartShelves: (clientId: string) =>
    [...applicationKeys.savedLibraryGames(clientId), 'smart-shelves'] as const,
  savedGameMembership: (clientId: string) =>
    [...applicationKeys.library(clientId), 'saved-game-membership'] as const,
  homeGameChoice: (clientId: string) =>
    [...applicationKeys.savedGameMembership(clientId), 'home-choice'] as const,
  savedGameMembershipUpdate: (clientId: string) =>
    [...applicationKeys.all(clientId), 'saved-library-membership'] as const,
  publicCatalog: (clientId: string) =>
    [...applicationKeys.all(clientId), 'public-catalog'] as const,
  raChecks: (clientId: string) => [...applicationKeys.all(clientId), 'retro-achievements'] as const,
  raWorkingOn: (clientId: string, gameId: number, setId: number, accountUlid: string) =>
    [...applicationKeys.raChecks(clientId), 'working-on', gameId, setId, accountUlid] as const,
  savedRaGoals: (clientId: string, accountUlid: string) =>
    [...applicationKeys.raChecks(clientId), 'saved-goal-page', accountUlid] as const,
  raGoalAssessments: (clientId: string) =>
    [...applicationKeys.raChecks(clientId), 'goal-assessment'] as const,
  raCopyChecks: (clientId: string) =>
    [...applicationKeys.raChecks(clientId), 'copy-checks'] as const,
  raSavedGame: (clientId: string, gameId: number | null) =>
    [...applicationKeys.raChecks(clientId), 'saved-game', gameId] as const,
  raGamePlayTargets: (clientId: string) =>
    [...applicationKeys.raChecks(clientId), 'game-play-targets'] as const,
  raSelectedProgress: (clientId: string) =>
    [...applicationKeys.raChecks(clientId), 'selected-account-progress'] as const,
  raSetProgress: (clientId: string, account: string | null) =>
    [...applicationKeys.raSelectedProgress(clientId), 'all-sets', account] as const,
  blindMode: (clientId: string) => [...applicationKeys.all(clientId), 'blind-mode'] as const,
  raSelectedProfile: (clientId: string) =>
    [...applicationKeys.raChecks(clientId), 'selected-profile'] as const,
  raGameSets: (clientId: string, gameId: number | null) =>
    [...applicationKeys.raChecks(clientId), 'game-sets', gameId] as const,
  allIssues: (clientId: string) => [...applicationKeys.all(clientId), 'scan-issues'] as const,
  issues: (clientId: string, request: ScanIssuePageRequest) =>
    [...applicationKeys.allIssues(clientId), request] as const,
  folderWatch: (clientId: string) => [...applicationKeys.all(clientId), 'folder-watch'] as const,
  scanActivity: (clientId: string) => [...applicationKeys.all(clientId), 'scan-activity'] as const,
  scanHistory: (clientId: string) => [...applicationKeys.all(clientId), 'scan-history'] as const,
  capabilities: (clientId: string) => [...applicationKeys.all(clientId), 'capabilities'] as const,
};

export const libraryOverviewQueryOptions = (client: ApplicationClient) =>
  queryOptions({
    queryKey: applicationKeys.overview(client.id),
    queryFn: () => client.readLibraryOverview(),
    networkMode: 'always',
    retry: false,
  });

export const libraryPageQueryOptions = (
  client: ApplicationClient,
  request: LibraryPageRequest,
  revision: string,
) =>
  queryOptions({
    queryKey: applicationKeys.page(client.id, request, revision),
    queryFn: async () => {
      const page = await client.readLibraryPage(request);
      if (page.revision !== revision)
        throw new ApplicationError({
          code: 'library_changed',
          message:
            'The library changed while this page was loading. Reload the library to match its totals and files.',
        });
      return page;
    },
    // A route keeps one page. Visited scopes must not grow an inventory cache.
    gcTime: 0,
    networkMode: 'always',
    retry: false,
  });

export const MEGA_DRIVE_SYSTEM_ID = 1;
export const NINTENDO_64_SYSTEM_ID = 2;
export const SUPER_NINTENDO_SYSTEM_ID = 3;
export const GAME_BOY_SYSTEM_ID = 4;
export const GAME_BOY_ADVANCE_SYSTEM_ID = 5;
export const GAME_BOY_COLOR_SYSTEM_ID = 6;
export const NES_FAMICOM_SYSTEM_ID = 7;
export const PC_ENGINE_SYSTEM_ID = 8;
export const SEGA_32X_SYSTEM_ID = 10;
export const MASTER_SYSTEM_ID = 11;
export const ATARI_LYNX_SYSTEM_ID = 13;
export const NEO_GEO_POCKET_SYSTEM_ID = 14;
export const GAME_GEAR_SYSTEM_ID = 15;
export const ATARI_JAGUAR_SYSTEM_ID = 17;
export const NINTENDO_DS_SYSTEM_ID = 18;
export const POKEMON_MINI_SYSTEM_ID = 24;
export const ATARI_2600_SYSTEM_ID = 25;
export const NEO_GEO_CARTRIDGE_SYSTEM_ID = 27;
export const VIRTUAL_BOY_SYSTEM_ID = 28;
export const MSX_SYSTEM_ID = 29;
export const SG_1000_SYSTEM_ID = 33;
export const AMSTRAD_CPC_SYSTEM_ID = 37;
export const APPLE_II_SYSTEM_ID = 38;
export const COLECOVISION_SYSTEM_ID = 44;
export const VECTREX_SYSTEM_ID = 46;
export const PC_8800_SYSTEM_ID = 47;
export const ATARI_7800_SYSTEM_ID = 51;
export const WONDERSWAN_SYSTEM_ID = 53;
export const CHANNEL_F_SYSTEM_ID = 57;
export const SUPERVISION_SYSTEM_ID = 63;
export const MEGA_DUCK_SYSTEM_ID = 69;
export const ARDUBOY_SYSTEM_ID = 71;
export const ELEKTOR_SYSTEM_ID = 75;
export const NINTENDO_DSI_SYSTEM_ID = 78;
export const UZEBOX_SYSTEM_ID = 80;
export const FAMICOM_DISK_SYSTEM_ID = 81;

export interface RetroAchievementsRequest {
  clientId: string;
  service: NonNullable<ApplicationClient['retroAchievements']>;
  copyId: string;
  systemId:
    | typeof MEGA_DRIVE_SYSTEM_ID
    | typeof NINTENDO_64_SYSTEM_ID
    | typeof SUPER_NINTENDO_SYSTEM_ID
    | typeof GAME_BOY_SYSTEM_ID
    | typeof GAME_BOY_ADVANCE_SYSTEM_ID
    | typeof GAME_BOY_COLOR_SYSTEM_ID
    | typeof NES_FAMICOM_SYSTEM_ID
    | typeof PC_ENGINE_SYSTEM_ID
    | typeof MEGA_DUCK_SYSTEM_ID
    | typeof ARDUBOY_SYSTEM_ID
    | typeof ELEKTOR_SYSTEM_ID
    | typeof UZEBOX_SYSTEM_ID
    | typeof NEO_GEO_CARTRIDGE_SYSTEM_ID
    | typeof MSX_SYSTEM_ID
    | typeof COLECOVISION_SYSTEM_ID
    | typeof VECTREX_SYSTEM_ID
    | typeof AMSTRAD_CPC_SYSTEM_ID
    | typeof APPLE_II_SYSTEM_ID
    | typeof PC_8800_SYSTEM_ID
    | typeof CHANNEL_F_SYSTEM_ID
    | typeof SUPERVISION_SYSTEM_ID
    | typeof SEGA_32X_SYSTEM_ID
    | typeof ATARI_2600_SYSTEM_ID
    | typeof ATARI_7800_SYSTEM_ID
    | typeof ATARI_LYNX_SYSTEM_ID
    | typeof ATARI_JAGUAR_SYSTEM_ID
    | typeof NEO_GEO_POCKET_SYSTEM_ID
    | typeof POKEMON_MINI_SYSTEM_ID
    | typeof VIRTUAL_BOY_SYSTEM_ID
    | typeof WONDERSWAN_SYSTEM_ID
    | typeof MASTER_SYSTEM_ID
    | typeof GAME_GEAR_SYSTEM_ID
    | typeof SG_1000_SYSTEM_ID
    | typeof NINTENDO_DS_SYSTEM_ID
    | typeof NINTENDO_DSI_SYSTEM_ID
    | typeof FAMICOM_DISK_SYSTEM_ID;
  sha256: string;
  available: boolean;
}

type SavedRaCheck = Pick<RaGameOwnership, 'identity'> & Partial<Pick<RaGameOwnership, 'ownership'>>;

const retroAchievementsCheckKey = ({
  clientId,
  copyId,
  systemId,
  sha256,
  available,
}: RetroAchievementsRequest) =>
  [...applicationKeys.raCopyChecks(clientId), copyId, systemId, sha256, available] as const;

export function retroAchievementsCheckMutationOptions(
  request: RetroAchievementsRequest,
  cache: QueryClient,
) {
  const queryKey = retroAchievementsCheckKey(request);
  return mutationOptions({
    mutationKey: [...queryKey, 'check'] as const,
    mutationFn: () => request.service.check(request.copyId, request.systemId),
    networkMode: 'always',
    retry: false,
    onSuccess: async (checked) => {
      if (!checked.identity) return;
      const sameObservation = checked.identity.observation?.fileSha256 === request.sha256;
      const rawPlaySystem =
        request.systemId === SUPER_NINTENDO_SYSTEM_ID
          ? 'super_nintendo'
          : request.systemId === GAME_BOY_ADVANCE_SYSTEM_ID
            ? 'game_boy_advance'
            : null;
      if (
        rawPlaySystem &&
        sameObservation &&
        checked.identity.observation?.rawInput === true &&
        checked.identity.state === 'listed_compatible'
      ) {
        const key = [
          ...retroArchRawCartridgePlayKey(
            request.clientId,
            request.copyId,
            request.sha256,
            rawPlaySystem,
          ),
          'outcome',
        ] as const;
        const clearRefusal = (outcome: RetroArchPlayOutcome | null | undefined) =>
          outcome && retroArchCopyRefused(outcome.result, outcome.error) ? null : outcome;
        cache.setQueriesData({ queryKey: key, exact: true }, clearRefusal);
        cache.setQueriesData(
          { queryKey: [...key, checked.identity.listing.captureSha256] },
          clearRefusal,
        );
      }
      const playTargets = { queryKey: applicationKeys.raGamePlayTargets(request.clientId) };
      await Promise.all([
        cache.cancelQueries({ queryKey, exact: true }),
        cache.cancelQueries(playTargets),
      ]);
      // Retain the confirmed result when the follow-up read fails.
      if (sameObservation && cache.getQueryState(queryKey)) {
        cache.setQueryData<SavedRaCheck>(queryKey, { identity: checked.identity });
      }
      // Identity publication advances the inventory revision, even if this view
      // already belongs to an older file observation. Future pages need that revision.
      await Promise.all([
        cache.invalidateQueries({
          queryKey: applicationKeys.overview(request.clientId),
          exact: true,
        }),
        cache.invalidateQueries(playTargets),
        rawPlaySystem ? refreshRecentRetroArchPlay(cache, request.clientId) : undefined,
        sameObservation
          ? cache.invalidateQueries({ queryKey, exact: true })
          : cache.resetQueries({ queryKey, exact: true }),
      ]);
    },
  });
}

const savedRaProgressKey = (clientId: string, gameId: number) =>
  [...applicationKeys.raSelectedProgress(clientId), gameId] as const;

export type SavedAchievementDatesRequest = Pick<
  RetroAchievementsRequest,
  'clientId' | 'service'
> & {
  gameId: number;
  accountUlid: string;
  capture: { sourceUrl: string; fetchedAt: string; responseSha256: string };
};

export type SavedAchievementFilter = Parameters<
  SavedAchievementDatesRequest['service']['readAchievementDates']
>[3];

export function useSavedAchievementDates(
  { clientId, service, gameId, accountUlid, capture }: SavedAchievementDatesRequest,
  cursor: string | null,
  filter: SavedAchievementFilter,
) {
  return useQuery({
    queryKey: [
      ...savedRaProgressKey(clientId, gameId),
      'dates',
      accountUlid,
      capture.sourceUrl,
      capture.fetchedAt,
      capture.responseSha256,
      filter,
      cursor,
    ],
    queryFn: () => service.readAchievementDates(gameId, accountUlid, cursor, filter),
    gcTime: 0,
    networkMode: 'always',
    retry: false,
  });
}

export function useSavedRetroAchievementsProgress(
  clientId: string,
  service: RetroAchievementsRequest['service'],
  gameId: number,
) {
  return useQuery({
    queryKey: savedRaProgressKey(clientId, gameId),
    queryFn: () => service.readProgress(gameId),
    gcTime: 0,
    networkMode: 'always',
    retry: false,
  });
}

export function useRefreshRetroAchievementsProgress(
  clientId: string,
  service: RetroAchievementsRequest['service'],
  gameId: number,
  accountUlid: string | undefined,
) {
  const cache = useQueryClient();
  const queryKey = savedRaProgressKey(clientId, gameId);
  const mutationKey = [...queryKey, 'refresh'] as const;
  const refresh = useMutation({
    mutationKey,
    mutationFn: (accountUlid: string) => service.refreshProgress(gameId, accountUlid),
    // The native Web API client reports its own connection failure. Do not queue this click.
    networkMode: 'always',
    retry: false,
    onSuccess: async (_, account) => {
      const assessments = { queryKey: applicationKeys.raGoalAssessments(clientId) };
      const sets = { queryKey: applicationKeys.raSetProgress(clientId, account) };
      await Promise.all([cache.cancelQueries(assessments), cache.cancelQueries(sets)]);
      await Promise.all([cache.invalidateQueries(assessments), cache.invalidateQueries(sets)]);
    },
    onSettled: async () => {
      await cache.cancelQueries({ queryKey, exact: true });
      await cache.invalidateQueries({ queryKey, exact: true });
    },
  });
  const attempts = useMutationState({
    filters: { mutationKey, exact: true },
    select: (mutation) => mutation.state,
  });
  return {
    refresh: refresh.mutate,
    refreshing: attempts.some(({ status }) => status === 'pending'),
    latest: attempts.filter(({ variables }) => variables === accountUlid).at(-1),
  };
}

function useSavedRetroAchievementsCheck(request: RetroAchievementsRequest | null) {
  return useQuery({
    queryKey: request ? retroAchievementsCheckKey(request) : ['no-retro-achievements-copy'],
    queryFn: request
      ? async (): Promise<SavedRaCheck> => {
          const { service, copyId, systemId, sha256, available } = request;
          const result = await service.read(copyId, systemId);
          if (
            result.ownership.state !== 'hash_unavailable' &&
            (!available || result.identity.observation?.fileSha256 !== sha256)
          ) {
            throw new ApplicationError({
              code: 'library_changed',
              message:
                'The saved check and file details refer to different inventory observations.',
            });
          }
          return result;
        }
      : skipToken,
    gcTime: 0,
    networkMode: 'always',
    retry: false,
  });
}

export function useRetroAchievementsCheck(request: RetroAchievementsRequest) {
  const cache = useQueryClient();
  const saved = useSavedRetroAchievementsCheck(request);
  const options = retroAchievementsCheckMutationOptions(request, cache);
  const check = useMutation(options);
  const mutation = { mutationKey: options.mutationKey, exact: true };
  const checking = useIsMutating(mutation) > 0;
  return { saved, check, checking, isChecking: () => cache.isMutating(mutation) > 0 };
}

export const scanIssueQueryOptions = (client: ApplicationClient, request: ScanIssuePageRequest) =>
  queryOptions({
    queryKey: applicationKeys.issues(client.id, request),
    queryFn: () => client.readScanIssues(request),
    gcTime: 0,
    networkMode: 'always',
    retry: false,
  });

export const scanJobPageQueryOptions = (client: ApplicationClient, request: ScanJobPageRequest) =>
  queryOptions({
    queryKey: [...applicationKeys.scanHistory(client.id), request] as const,
    queryFn: () => client.readScanJobPage(request),
    gcTime: 0,
    networkMode: 'always',
    retry: false,
  });

export const capabilitiesQueryOptions = (client: ApplicationClient) =>
  queryOptions({
    queryKey: applicationKeys.capabilities(client.id),
    queryFn: () => client.readCapabilities(),
    networkMode: 'always',
    retry: false,
  });

export type RetroAchievementsSetsClient = NonNullable<ApplicationClient['retroAchievementsSets']>;
export type SavedPublicHashPageClient = NonNullable<ApplicationClient['savedPublicHashPage']>;
export type PublicCatalogClient = NonNullable<ApplicationClient['publicCatalog']>;
export type RaContentAdvisoriesClient = NonNullable<ApplicationClient['raContentAdvisories']>;
export type LaunchModeClient = NonNullable<ApplicationClient['launchModePreference']>;
export type NotificationProfilesClient = NonNullable<ApplicationClient['notificationProfiles']>;
export type NotificationProfileView = Awaited<ReturnType<NotificationProfilesClient['view']>>;
export type NotificationProfilePage = Awaited<ReturnType<NotificationProfilesClient['list']>>;
export type MemoriesClient = NonNullable<ApplicationClient['memories']>;
type MemoryPage = Awaited<ReturnType<MemoriesClient['list']>>;
export type MemorySummary = MemoryPage['memories'][number];
export type Memory = NonNullable<Awaited<ReturnType<MemoriesClient['read']>>>;
export type MemoryFields = Parameters<MemoriesClient['add']>[0];
export type MemoryImageEdit = Parameters<MemoriesClient['edit']>[3];
export type RaPlayerGoalClient = NonNullable<ApplicationClient['raPlayerGoal']>;
export type SavedRaGoalsClient = NonNullable<ApplicationClient['savedRaGoals']>;
export type ManualShelvesClient = NonNullable<ApplicationClient['manualShelves']>;
export type SmartShelvesClient = NonNullable<ApplicationClient['smartShelves']>;
export type ShelfChecklistExportClient = NonNullable<
  ApplicationClient['exportShelfChecklistReference']
>;
export type ShelfChecklistRevisionClient = NonNullable<
  ApplicationClient['shelfChecklistRevisions']
>;
export type GameContributorCreditsClient = NonNullable<ApplicationClient['readSavedGameCredits']>;
export type GameWrapUpsClient = NonNullable<ApplicationClient['raGameWrapUps']>;
export type RaWorkingOnClient = NonNullable<ApplicationClient['raWorkingOn']>;
export type RaWorkingOnNotesClient = NonNullable<ApplicationClient['raWorkingOnNotes']>;
export type RaProfileClient = NonNullable<ApplicationClient['retroAchievementsProfiles']>;
export type RaCredentialsClient = NonNullable<ApplicationClient['retroAchievementsCredentials']>;
export type SavedGameSetProgressClient = NonNullable<ApplicationClient['readSavedGameSetProgress']>;
export type BlindModeClient = NonNullable<ApplicationClient['blindMode']>;

/** Every spoiler consumer reads the same Blind choice, so turning it on closes their reveals. */
export const blindModeQueryOptions = (clientId: string, service: BlindModeClient | null) =>
  queryOptions({
    queryKey: applicationKeys.blindMode(clientId),
    queryFn: service ? service.read : skipToken,
    networkMode: 'always',
    retry: false,
  });

export const raWebApiKeyStatusQueryOptions = (clientId: string, service: RaCredentialsClient) =>
  queryOptions({
    queryKey: ['ra-web-api-key-status', clientId] as const,
    queryFn: service.status,
    networkMode: 'always',
    retry: false,
  });

export const raSelectedProfileQueryOptions = (clientId: string, service: RaProfileClient) =>
  queryOptions({
    queryKey: applicationKeys.raSelectedProfile(clientId),
    queryFn: service.selected,
    networkMode: 'always',
    retry: false,
  });

export function raProfileSelectionOptions(
  clientId: string,
  service: RaProfileClient,
  cache: QueryClient,
) {
  const selectedKey = applicationKeys.raSelectedProfile(clientId);
  return mutationOptions({
    mutationKey: [...selectedKey, 'select'],
    mutationFn: (accountUlid: string | null) => service.select(accountUlid),
    networkMode: 'always',
    retry: false,
    onSuccess: async (profile) => {
      await cache.cancelQueries({ queryKey: selectedKey, exact: true });
      cache.setQueryData(selectedKey, profile);
      await cache.resetQueries({ queryKey: applicationKeys.raSelectedProgress(clientId) });
    },
  });
}

export const raWorkingOnPageQueryOptions = (
  clientId: string,
  service: RaWorkingOnClient,
  gameId: number,
  setId: number,
  accountUlid: string,
  cursor: string | null,
) =>
  queryOptions({
    queryKey: [
      ...applicationKeys.raWorkingOn(clientId, gameId, setId, accountUlid),
      cursor,
    ] as const,
    queryFn: () => service.read(gameId, setId, accountUlid, cursor),
    gcTime: 0,
    networkMode: 'always',
    retry: false,
  });

export function savedRetroAchievementsSetsQueryOptions(
  clientId: string,
  service: RetroAchievementsSetsClient | null,
  gameId: number | null,
  revision: string,
) {
  return queryOptions({
    queryKey: [...applicationKeys.raGameSets(clientId, gameId), revision] as const,
    queryFn: service && gameId !== null ? () => service.read(gameId) : skipToken,
    networkMode: 'always',
    retry: false,
  });
}

export function useGameAchievementSets(
  clientId: string,
  service: RetroAchievementsSetsClient | null,
  gameId: number | null,
  revision: string,
  requestedSet: number | null | undefined,
) {
  const result = useQuery(
    savedRetroAchievementsSetsQueryOptions(clientId, service, gameId, revision),
  );
  const catalog = result.data;
  const sets = catalog?.sets.filter((set) => !set.kind.startsWith('planned_'));
  const selected = sets?.find((set) => set.setId === requestedSet);
  const additionalSet = selected?.kind === 'base' ? undefined : selected;
  const baseSets = sets?.filter((set) => set.kind === 'base');
  const viewedSet = selected ?? (baseSets?.length === 1 ? baseSets[0] : undefined);
  const canReadSets = service !== null && gameId !== null;
  const openingSet = requestedSet !== undefined && canReadSets && result.isPending;
  const fallback = requestedSet !== undefined && !openingSet && !selected;
  return { result, catalog, sets, additionalSet, viewedSet, openingSet, fallback, canReadSets };
}

export function savedRaContentAdvisoriesQueryOptions(
  clientId: string,
  service: RaContentAdvisoriesClient | null,
  gameId: number | null,
  setId: number | undefined,
  revision: string,
) {
  return queryOptions({
    queryKey: [...applicationKeys.raChecks(clientId), 'set-advisories', gameId, setId, revision],
    queryFn:
      service && gameId !== null && setId !== undefined
        ? () => service.read(gameId, setId)
        : skipToken,
    gcTime: 0,
    networkMode: 'always',
    retry: false,
  });
}

export function savedRaArtworkAdvisoriesQueryOptions(
  clientId: string,
  service: RaContentAdvisoriesClient | null,
  gameId: number | null,
  revision: string,
) {
  return queryOptions({
    queryKey: [...applicationKeys.raChecks(clientId), 'artwork-advisories', gameId, revision],
    queryFn: service && gameId !== null ? () => service.readArtwork(gameId) : skipToken,
    gcTime: 0,
    networkMode: 'always',
    retry: false,
  });
}
export type RetroArchSetupClient = NonNullable<ApplicationClient['retroArchSetup']>;
export type CartridgeSaveHandoffClient = NonNullable<ApplicationClient['cartridgeSaveHandoff']>;
export type WorkspaceSaveHandoffClient = NonNullable<ApplicationClient['saveHandoff']>;
export type ManualSaveClient = NonNullable<ApplicationClient['manualSaves']>;
export type SaveHistoryClient = NonNullable<ApplicationClient['saveHistory']>;
export type SaveHistoryEntry = NonNullable<
  Awaited<ReturnType<SaveHistoryClient['list']>>
>['entries'][number];
export type SavedSnapshot = SaveHistoryEntry['snapshot'];
export type RetroArchSetupSystem = Parameters<RetroArchSetupClient['readSaved']>[0];
export type RetroArchRecoveryKind = Parameters<RetroArchSetupClient['readRecovery']>[2];

export type RetroArchPlayCapabilities = Pick<
  Capabilities,
  'emulatorLaunch' | 'retroarchGameBoyPlay' | 'retroarchNesTemporaryPlay'
> &
  Partial<
    Pick<
      Capabilities,
      | 'retroarchGameBoyColorTemporaryPlay'
      | 'retroarchSuperNintendoTemporaryPlay'
      | 'retroarchGameBoyAdvanceTemporaryPlay'
    >
  >;

export function retroArchPlayProfile(
  capabilities: RetroArchPlayCapabilities | undefined,
  system: RetroArchSetupSystem,
  gameBoyColor = false,
) {
  if (system === 'super_nintendo') {
    if (!capabilities?.retroarchSuperNintendoTemporaryPlay) return null;
    return capabilities.emulatorLaunch ? 'windows_super_nintendo' : 'linux_super_nintendo';
  }
  if (system === 'game_boy_advance') {
    if (!capabilities?.retroarchGameBoyAdvanceTemporaryPlay) return null;
    return capabilities.emulatorLaunch ? 'windows_game_boy_advance' : 'linux_game_boy_advance';
  }
  if (gameBoyColor) {
    if (!capabilities?.retroarchGameBoyColorTemporaryPlay) return null;
    return capabilities.emulatorLaunch ? 'windows_game_boy_color' : 'linux_game_boy_color';
  }
  if (capabilities?.emulatorLaunch) return 'windows';
  if (system === 'game_boy' && capabilities?.retroarchGameBoyPlay) return 'linux_game_boy';
  if (system === 'nes_famicom' && capabilities?.retroarchNesTemporaryPlay) return 'linux_nes';
  return null;
}
export type RetroArchPlayTarget = NonNullable<
  Awaited<ReturnType<RetroArchSetupClient['readRecentPlay']>>
>;
export type PpssppPlayClient = NonNullable<ApplicationClient['ppssppPlay']>;
export type NesPatchPreparationClient = NonNullable<ApplicationClient['nesPatchPreparation']>;
export type CatalogPatchPreparationClient = NonNullable<
  ApplicationClient['catalogPatchPreparation']
>;

type PreparedCopyResult = Awaited<ReturnType<CatalogPatchPreparationClient['open']>>;

function openPreparedCopyMessage(result: PreparedCopyResult) {
  switch (result?.state) {
    case 'opened':
      return null;
    case 'outside_library_folder':
      return 'This copy is outside the source’s Library folder. Add its folder to Library and check the file.';
    case 'receipt_for_another_source':
      return 'Choose a preparation receipt for this source file.';
    case 'receipt_not_recorded':
      return 'This receipt does not match a preparation saved in this workspace.';
    case 'receipt_version_changed':
      return 'This receipt uses an earlier cartridge check. Check the prepared file in Library.';
    case 'source_changed':
      return 'The source file changed or is unavailable. Rescan its folder and check it again.';
    case 'output_missing':
      return 'The prepared file is missing from its recorded location.';
    case 'output_changed':
      return 'The prepared file has changed. Check its location or prepare a new copy.';
    case 'listing_changed':
      return 'The saved listing changed. Prepare a new copy with the current listing.';
    case 'read_limit_exceeded':
      return 'The prepared file exceeds the read limit.';
    case 'location_occupied':
      return 'Library already tracks a different copy at this location. Check that copy in Library.';
    case undefined:
      return 'Opening a prepared copy is unavailable on this device.';
  }
}

type PreparedOpenOverview = {
  token: symbol;
  previousScan: string;
  refreshedScan: string | null;
};

export function libraryScanKey(overview: LibraryOverview | undefined) {
  return JSON.stringify([
    overview?.lastScan ?? null,
    overview?.roots.map(({ root }) => root.lastScannedAt) ?? [],
  ]);
}

export function usePreparedOpenOverview(clientId: string) {
  return useQuery<PreparedOpenOverview>({
    queryKey: applicationKeys.preparedOpenOverview(clientId),
    queryFn: skipToken,
  }).data;
}

function refreshPreparedOpenOverview(cache: QueryClient, clientId: string) {
  const overviewKey = applicationKeys.overview(clientId);
  const noticeKey = applicationKeys.preparedOpenOverview(clientId);
  const queryCache = cache.getQueryCache();
  const overviewQuery = queryCache.find({ queryKey: overviewKey, exact: true });
  const token = Symbol();
  const previousScan = libraryScanKey(cache.getQueryData(overviewKey));
  cache.setQueryData<PreparedOpenOverview>(noticeKey, { token, previousScan, refreshedScan: null });

  function finish(refreshedScan: string) {
    cache.setQueryData<PreparedOpenOverview>(noticeKey, (current) =>
      current?.token === token && current.refreshedScan === null
        ? { ...current, refreshedScan }
        : current,
    );
  }

  // Capture the actual overview publication before another read can replace it.
  const stop = queryCache.subscribe((event) => {
    if (
      event.query === overviewQuery &&
      event.type === 'updated' &&
      event.action.type === 'success' &&
      !event.action.manual
    ) {
      finish(libraryScanKey(cache.getQueryData(overviewKey)));
    }
  });
  return cache.invalidateQueries({ queryKey: overviewKey, exact: true }).finally(() => {
    stop();
    finish(previousScan);
  });
}

export function usePreparedCopyOpening<Copy>(
  clientId: string,
  mutationKey: readonly unknown[],
  open: (copy: Copy) => Promise<PreparedCopyResult>,
  onOpened: (entry: LibraryEntry) => void,
) {
  const cache = useQueryClient();
  const mutation = useMutation({
    mutationKey: [...mutationKey, 'open'],
    mutationFn: (copy: Copy) => open(copy),
    onSuccess: async (result) => {
      if (result?.state !== 'opened') return;
      onOpened(result.entry);
      await refreshCopyEvidence(cache, clientId, refreshPreparedOpenOverview(cache, clientId));
    },
    networkMode: 'always',
    retry: false,
  });
  const status = mutation.isError
    ? errorMessage(mutation.error)
    : mutation.isSuccess
      ? openPreparedCopyMessage(mutation.data)
      : null;
  return { ...mutation, status };
}

export type OpenPreparationReceiptClient = NonNullable<
  ApplicationClient['openPreparedCopyReceipt']
>;
export type PreparedCopyHistoryClient = NonNullable<ApplicationClient['preparedCopyHistory']>;

export type VerifyPreparationReceiptClient = NonNullable<
  ApplicationClient['verifyPreparedCopyReceipt']
>;
export type LocateCartridgeClient = NonNullable<ApplicationClient['locateCartridge']>;
export type DiscPlaylistReviewClient = NonNullable<ApplicationClient['reviewDiscPlaylist']>;
export type ExportReviewedPlaylistClient = NonNullable<
  ApplicationClient['exportReviewedDiscPlaylist']
>;
export type DiscPlaylistTracksClient = NonNullable<ApplicationClient['verifyDiscPlaylistTracks']>;
export type CueSheetReviewClient = NonNullable<ApplicationClient['reviewCueSheet']>;
export type DiscGdiReviewClient = NonNullable<ApplicationClient['reviewDiscGdi']>;
export type DiscPbpReviewClient = NonNullable<ApplicationClient['reviewDiscPbp']>;
export type DiscChdReviewClient = NonNullable<ApplicationClient['reviewDiscChd']>;
export type ChdParentComparisonClient = NonNullable<ApplicationClient['compareDiscChdParent']>;
export type DiscTocReviewClient = NonNullable<ApplicationClient['reviewDiscToc']>;
export type DiscCcdReviewClient = NonNullable<ApplicationClient['reviewDiscCcd']>;
export type DiscMdsReviewClient = NonNullable<ApplicationClient['reviewDiscMds']>;
export type DiscWbfsReviewClient = NonNullable<ApplicationClient['reviewDiscWbfs']>;
export type DiscUsbExtremeReviewClient = NonNullable<ApplicationClient['reviewDiscUsbExtreme']>;
export type VerifiedCartridgeCopyClient = NonNullable<ApplicationClient['verifiedNesCopy']>;
export type ExportPreparedCopyReceiptClient = NonNullable<
  ApplicationClient['exportPreparedCopyReceipt']
>;

export function usePreparedCopyReceiptExport(
  mutationKey: readonly unknown[],
  exportReceipt: ExportPreparedCopyReceiptClient | undefined,
) {
  const exportKey = [...mutationKey, 'export'];
  const isExporting = useIsMutating({ mutationKey: exportKey, exact: true }) > 0;
  const mutation = useMutation({
    mutationKey: exportKey,
    mutationFn: async (copy: Parameters<ExportPreparedCopyReceiptClient>[0]) =>
      exportReceipt?.(copy),
    networkMode: 'always',
    retry: false,
  });
  const status = mutation.isError
    ? errorMessage(mutation.error)
    : mutation.data?.directorySyncError
      ? 'The receipt was written, but the app could not finish syncing its folder.'
      : mutation.data
        ? 'Preparation receipt exported.'
        : null;
  return { ...mutation, isExporting, status };
}

export const retroArchPlayKey = (clientId: string) => ['retroarch-play', clientId] as const;
export const retroArchActivityKey = (clientId: string) =>
  [...retroArchPlayKey(clientId), 'activity'] as const;

export const retroArchRawCartridgePlayKey = (
  clientId: string,
  copyId: string,
  sha256: string,
  system: 'super_nintendo' | 'game_boy_advance',
) => [...retroArchPlayKey(clientId), copyId, sha256, system] as const;

export type RetroArchPlayOutcome = {
  result: Awaited<ReturnType<RetroArchSetupClient['play']>> | undefined;
  error: Error | null;
  session: Parameters<RetroArchSetupClient['play']>[0]['session'];
};

export function retroArchCopyRefused(result: RetroArchPlayOutcome['result'], error: Error | null) {
  return (
    result?.state === 'copy_rejected' ||
    result?.state === 'listing_unverified' ||
    (error instanceof ApplicationError && error.code === 'library_changed')
  );
}

function retroArchLaunchCommand(request: unknown): object | undefined {
  if (!request || typeof request !== 'object' || !('command' in request)) return undefined;
  if (!request.command || typeof request.command !== 'object') return undefined;
  return request.command;
}

export function retroArchLaunchOwner(request: unknown): number | null | undefined {
  const command = retroArchLaunchCommand(request);
  if (!command) return undefined;
  if ('expectedOwnerGameId' in command && typeof command.expectedOwnerGameId === 'number')
    return command.expectedOwnerGameId;
  if ('requireUnowned' in command && command.requireUnowned === true) return null;
  return undefined;
}

export function retroArchLaunchFromRequest(request: unknown):
  | {
      target: RetroArchPlayTarget;
      ownerGameId: number | null | undefined;
      session: Parameters<RetroArchSetupClient['play']>[0]['session'] | undefined;
      inputSnapshotId: string | null;
      savedStartAt: string | null;
      setup: { executable: string; core: string } | undefined;
    }
  | undefined {
  if (!request || typeof request !== 'object' || !('playTarget' in request)) return undefined;
  const command = retroArchLaunchCommand(request);
  if (!command) return undefined;
  const target = request.playTarget;
  if (!target || typeof target !== 'object') return undefined;
  const capture = 'listingCaptureSha256' in target ? target.listingCaptureSha256 : undefined;
  if (
    'copyId' in target &&
    typeof target.copyId === 'string' &&
    'fileName' in target &&
    typeof target.fileName === 'string' &&
    'sourceSha256' in target &&
    typeof target.sourceSha256 === 'string' &&
    'system' in target &&
    (target.system === 'game_boy' ||
      target.system === 'nes_famicom' ||
      target.system === 'super_nintendo' ||
      target.system === 'game_boy_advance') &&
    'pageGameId' in target &&
    typeof target.pageGameId === 'number' &&
    'raHash' in target &&
    typeof target.raHash === 'string' &&
    (target.system === 'nes_famicom'
      ? capture === undefined
      : typeof capture === 'string' || (target.system === 'game_boy' && capture === undefined))
  ) {
    const session = 'session' in command ? command.session : undefined;
    const setup = 'reviewedSetup' in command ? command.reviewedSetup : undefined;
    return {
      target: {
        copyId: target.copyId,
        fileName: target.fileName,
        sourceSha256: target.sourceSha256,
        pageGameId: target.pageGameId,
        raHash: target.raHash,
        system: target.system,
        ...(typeof capture === 'string' ? { listingCaptureSha256: capture } : {}),
      },
      ownerGameId: retroArchLaunchOwner(request),
      session:
        session === 'temporary_play' ||
        session === 'record_local_save' ||
        session === 'record_checkpoint'
          ? session
          : undefined,
      inputSnapshotId:
        'inputSnapshotId' in command && typeof command.inputSnapshotId === 'string'
          ? command.inputSnapshotId
          : null,
      savedStartAt:
        'savedStartAt' in request && typeof request.savedStartAt === 'string'
          ? request.savedStartAt
          : null,
      setup:
        setup &&
        typeof setup === 'object' &&
        'executable' in setup &&
        typeof setup.executable === 'string' &&
        'core' in setup &&
        typeof setup.core === 'string'
          ? { executable: setup.executable, core: setup.core }
          : undefined,
    };
  }
  return undefined;
}

export function sameRetroArchPlayTarget(
  left: RetroArchPlayTarget | undefined,
  right: RetroArchPlayTarget | undefined,
) {
  return (
    left !== undefined &&
    right !== undefined &&
    left.copyId === right.copyId &&
    left.sourceSha256 === right.sourceSha256 &&
    left.pageGameId === right.pageGameId &&
    left.raHash === right.raHash &&
    left.system === right.system &&
    left.listingCaptureSha256 === right.listingCaptureSha256
  );
}

const recentRetroArchPlayQueryOptions = (
  clientId: string,
  service: RetroArchSetupClient,
  forHome: boolean,
) =>
  queryOptions({
    queryKey: [...applicationKeys.recentRetroArchPlay(clientId), forHome],
    queryFn: () => service.readRecentPlay(forHome),
    networkMode: 'always',
    retry: false,
  });

export function useRecentHomeRetroArchPlay(
  clientId: string,
  service: RetroArchSetupClient,
  capabilities: RetroArchPlayCapabilities,
) {
  const includeHomeProfiles =
    capabilities.retroarchSuperNintendoTemporaryPlay === true ||
    capabilities.retroarchGameBoyAdvanceTemporaryPlay === true;
  return useQuery(recentRetroArchPlayQueryOptions(clientId, service, includeHomeProfiles));
}

export function useActiveRetroArchLaunch(
  clientId: string,
  capabilities: RetroArchPlayCapabilities | undefined,
  current: ReturnType<typeof useNativeRetroArchActivity>,
) {
  const submitted = useMutationState({
    filters: { mutationKey: retroArchPlayKey(clientId), status: 'pending' },
    select: (mutation) => retroArchLaunchFromRequest(mutation.state.variables),
  })
    .filter((play) => {
      if (!play) return false;
      const gameBoyColor =
        play.target.system === 'game_boy' && play.target.listingCaptureSha256 !== undefined;
      return retroArchPlayProfile(capabilities, play.target.system, gameBoyColor);
    })
    .at(-1);
  const request = current.data?.state === 'running' ? current.data.request : null;
  if (!request) return { launch: submitted, current };

  const target = activeRetroArchTarget(request);
  const savedStartAt =
    sameRetroArchPlayTarget(submitted?.target, target) &&
    submitted?.inputSnapshotId === request.inputSnapshotId
      ? submitted.savedStartAt
      : null;
  return {
    launch: {
      target,
      ownerGameId: request.ownerGameId,
      session: request.session,
      inputSnapshotId: request.inputSnapshotId,
      savedStartAt,
      setup: request.setup,
    },
    current,
  };
}

type RetroArchWindowScope = Pick<RetroArchPlayTarget, 'copyId' | 'sourceSha256' | 'pageGameId'>;

export function useRetroArchWindow(
  clientId: string,
  service: RetroArchSetupClient | null,
  scope: RetroArchWindowScope | null,
  launchId?: number,
) {
  const window = useQuery({
    queryKey: [
      ...retroArchPlayKey(clientId),
      'active-window',
      scope?.copyId,
      scope?.sourceSha256,
      scope?.pageGameId,
      launchId,
    ],
    queryFn:
      service && scope
        ? () => service.readActiveWindow(scope.copyId, scope.sourceSha256, scope.pageGameId)
        : skipToken,
    refetchInterval: service && scope ? 500 : false,
    gcTime: 0,
    networkMode: 'always',
    retry: false,
  });
  const activation = useMutation({
    mutationFn: async (request: RetroArchWindowScope & { windowId: number }) =>
      service?.returnToWindow(
        request.copyId,
        request.sourceSha256,
        request.pageGameId,
        request.windowId,
      ) ?? 'unavailable',
    networkMode: 'always',
    retry: false,
  });
  const windowId = service && scope && !window.isError ? (window.data ?? null) : null;
  const previous = activation.variables;
  const sameWindow =
    windowId !== null &&
    scope !== null &&
    previous?.copyId === scope.copyId &&
    previous.sourceSha256 === scope.sourceSha256 &&
    previous.pageGameId === scope.pageGameId &&
    previous.windowId === windowId;
  const returning = sameWindow && activation.isPending;
  const feedback = sameWindow
    ? activation.error
      ? errorMessage(activation.error)
      : activation.data === 'denied'
        ? 'Select RetroArch on the Windows taskbar.'
        : activation.data === 'unavailable'
          ? 'The RetroArch window is no longer available.'
          : null
    : null;

  return {
    canReturn: windowId !== null,
    returning,
    feedback,
    readError: window.isError
      ? 'Could not check the RetroArch window. Select RetroArch on the Windows taskbar.'
      : null,
    returnToWindow: () => {
      if (service && scope && windowId !== null && !returning) {
        activation.mutate({ ...scope, windowId });
      }
    },
  };
}

export function useNativeRetroArchActivity(clientId: string, service: RetroArchSetupClient | null) {
  const queryClient = useQueryClient();
  const submitting = useIsMutating({ mutationKey: retroArchPlayKey(clientId) }) > 0;
  const current = useQuery({
    queryKey: retroArchActivityKey(clientId),
    queryFn: service?.readActivity ?? skipToken,
    networkMode: 'always',
    retry: false,
    refetchInterval: ({ state }) =>
      submitting || (state.data !== undefined && state.data.state !== 'idle') ? 750 : false,
  });
  const previous = useRef({ clientId, activity: current.data });
  useEffect(() => {
    if (!current.isSuccess) return;
    const ended = previous.current;
    previous.current = { clientId, activity: current.data };
    // The original mutation handles its own receipt. A reloaded view only
    // learns about completion when the native reservation clears.
    if (
      current.data.state !== 'idle' ||
      ended.clientId !== clientId ||
      ended.activity === undefined ||
      ended.activity.state === 'idle' ||
      submitting
    )
      return;
    // A short session can finish between reads. If we saw preparation only,
    // refresh this client's cached save reads without assuming a copy.
    const request = ended.activity.state === 'running' ? ended.activity.request : undefined;
    const copy = request ? [request.scope.copyId, request.scope.sourceSha256] : [];
    const reads: QueryFilters[] = [
      {
        queryKey: [...retroArchPlayKey(clientId), ...copy, ...(request ? [request.system] : [])],
        predicate: ({ queryKey }) =>
          queryKey.includes('checkpoint') || queryKey.includes('save-history'),
      },
      { queryKey: ['retroarch-recovery-files', clientId, ...copy] },
      { queryKey: applicationKeys.raGamePlayTargets(clientId) },
    ];
    void Promise.all([
      refreshRecentRetroArchPlay(queryClient, clientId),
      refreshSaveHistory(queryClient, clientId),
      ...reads.map(async (read) => {
        await queryClient.cancelQueries(read);
        await queryClient.invalidateQueries(read);
      }),
    ]);
  }, [clientId, current.data, current.isSuccess, queryClient, submitting]);
  return current;
}

export function activeRetroArchTarget(
  request: Extract<
    Awaited<ReturnType<RetroArchSetupClient['readActivity']>>,
    { state: 'running' }
  >['request'],
): RetroArchPlayTarget {
  return {
    ...request.scope,
    fileName: request.fileName ?? 'File name unavailable',
    system: request.system,
    raHash: request.raHash,
    ...(request.listingCaptureSha256 && { listingCaptureSha256: request.listingCaptureSha256 }),
  };
}

export function useRetroArchGameMatch(
  clientId: string,
  service: RetroAchievementsRequest['service'] | null,
  target: RetroArchPlayTarget | undefined,
) {
  const scopedRaw = target?.listingCaptureSha256 !== undefined;
  const systems = {
    game_boy: scopedRaw ? GAME_BOY_COLOR_SYSTEM_ID : GAME_BOY_SYSTEM_ID,
    game_boy_advance: GAME_BOY_ADVANCE_SYSTEM_ID,
    nes_famicom: NES_FAMICOM_SYSTEM_ID,
    super_nintendo: SUPER_NINTENDO_SYSTEM_ID,
  } as const;
  const systemId = target && systems[target.system];
  const saved = useSavedRetroAchievementsCheck(
    target && service && systemId !== undefined
      ? {
          clientId,
          service,
          copyId: target.copyId,
          systemId,
          sha256: target.sourceSha256,
          available: true,
        }
      : null,
  );
  const ownership = saved.data?.ownership;
  const identity = saved.data?.identity;
  const currentCopy =
    target &&
    saved.isSuccess &&
    identity?.copyId === target.copyId &&
    identity.systemId === systemId &&
    identity.observation?.raHash === target.raHash &&
    identity.observation.fileSha256 === target.sourceSha256 &&
    (!scopedRaw || identity.observation.rawInput === true);
  const listing = currentCopy && identity.state === 'listed_compatible' ? identity.listing : null;
  return {
    saved,
    listing,
    match: currentCopy && ownership?.state === 'matched' ? { game: ownership.game, listing } : null,
  };
}

export async function refreshRecentRetroArchPlay(queryClient: QueryClient, clientId: string) {
  const recentPlay = { queryKey: applicationKeys.recentRetroArchPlay(clientId) };
  // The first read can be pending when play or a scan publishes fresh evidence.
  await queryClient.cancelQueries(recentPlay);
  await queryClient.invalidateQueries(recentPlay);
}

export type PspHomebrewSourceFormat = 'pbp' | 'zip';

export type PspHomebrewCheckOutcome = {
  receipt: Awaited<ReturnType<PpssppPlayClient['checkHomebrew']>>;
  error: Error | null;
};

export const pspHomebrewCheckOptions = (
  clientId: string,
  copyId: string,
  sourceSha256: string,
  sourceFormat: PspHomebrewSourceFormat,
) =>
  queryOptions<PspHomebrewCheckOutcome | null>({
    queryKey: ['psp-homebrew-check', clientId, copyId, sourceSha256, sourceFormat] as const,
    queryFn: skipToken,
  });

export const savedPpssppPackageOptions = (clientId: string, service: PpssppPlayClient) =>
  queryOptions({
    queryKey: [...applicationKeys.all(clientId), 'ppsspp-package'],
    queryFn: () => service.readSavedPackage(),
    networkMode: 'always',
    retry: false,
  });

export const savedRetroArchQueryOptions = (
  clientId: string,
  service: RetroArchSetupClient,
  system: RetroArchSetupSystem,
) =>
  queryOptions({
    queryKey: [...applicationKeys.all(clientId), 'saved-retroarch-files', system] as const,
    queryFn: () => service.readSaved(system),
    networkMode: 'always',
    retry: false,
  });

export const selectFolderMutationOptions = (client: ApplicationClient, queryClient: QueryClient) =>
  mutationOptions({
    mutationKey: [...applicationKeys.all(client.id), 'select-folder'],
    mutationFn: async (root: LibraryRoot | void): Promise<ScanRequest | null> => {
      if (!root) {
        const rootPath = await client.selectFolder();
        return rootPath ? { kind: 'path', rootPath } : null;
      }
      if (!client.rebindRoot) throw new Error('Choosing a new folder location is unavailable.');
      // The core compares the stored canonical path exactly; never pass displayPath output.
      const review = await client.rebindRoot.review(root.id, root.path);
      const rootPath = await client.selectFolder('Choose the folder’s new location');
      return rootPath ? { kind: 'rebind', review, rootPath } : null;
    },
    onError: (error) => {
      if (
        error instanceof ApplicationError &&
        (error.code === 'root_binding_changed' || error.code === 'root_not_found')
      ) {
        return refreshScanEvidence(queryClient, client);
      }
    },
    networkMode: 'always',
    retry: false,
  });

export type ScanRequest =
  | { kind: 'path'; rootPath: string }
  | { kind: 'root'; rootId: string; rootPath: string }
  | { kind: 'rebind'; review: RootRebindReview; rootPath: string };

export const scanMutationOptions = (client: ApplicationClient, queryClient: QueryClient) =>
  mutationOptions({
    mutationKey: scanMutationKey(client),
    mutationFn: (request: ScanRequest) => {
      switch (request.kind) {
        case 'path':
          return client.scanFolder(request.rootPath);
        case 'root':
          return client.refreshRoot(request.rootId);
        case 'rebind':
          if (!client.rebindRoot) throw new Error('Choosing a new folder location is unavailable.');
          return client.rebindRoot.apply(request.review, request.rootPath);
      }
    },
    networkMode: 'always',
    // A failed command may have persisted scan evidence; refresh its authoritative reads.
    onSettled: () => refreshScanEvidence(queryClient, client),
    retry: false,
  });

const scanMutationKey = (client: ApplicationClient) => [...applicationKeys.all(client.id), 'scan'];

const relatedScanEvidenceKeys = (clientId: string) => [
  applicationKeys.scanActivity(clientId),
  applicationKeys.scanHistory(clientId),
];

export function refreshCopyEvidence(
  queryClient: QueryClient,
  clientId: string,
  overviewRefresh?: Promise<void>,
) {
  const overview = overviewRefresh
    ? queryClient
        .getQueryCache()
        .find({ queryKey: applicationKeys.overview(clientId), exact: true })
    : undefined;
  const history = { queryKey: applicationKeys.saveHistory(clientId) };
  return Promise.all([
    overviewRefresh,
    queryClient.invalidateQueries({
      queryKey: applicationKeys.library(clientId),
      predicate: (query) => query !== overview && !matchQuery(history, query),
    }),
    refreshSaveHistory(queryClient, clientId),
    refreshRecentRetroArchPlay(queryClient, clientId),
    // Pending first reads may still be using the previous inventory snapshot.
    Promise.all([
      queryClient.cancelQueries({ queryKey: applicationKeys.raGamePlayTargets(clientId) }),
      queryClient.cancelQueries({ queryKey: applicationKeys.raCopyChecks(clientId) }),
    ]).then(() => queryClient.invalidateQueries({ queryKey: applicationKeys.raChecks(clientId) })),
  ]);
}

export function refreshPreparedCopyHistory(
  queryClient: QueryClient,
  clientId: string,
  copyId: string,
) {
  const history = { queryKey: applicationKeys.preparedCopyHistory(clientId, copyId) };
  const overview = { queryKey: applicationKeys.overview(clientId), exact: true };
  // A first read may still hold the snapshot from before publication.
  return Promise.all([
    queryClient.cancelQueries(history),
    queryClient.cancelQueries(overview),
  ]).then(() =>
    Promise.all([queryClient.invalidateQueries(history), queryClient.invalidateQueries(overview)]),
  );
}

async function refreshScanEvidence(queryClient: QueryClient, client: ApplicationClient) {
  await Promise.all([
    refreshCopyEvidence(queryClient, client.id),
    ...relatedScanEvidenceKeys(client.id).map((queryKey) =>
      queryClient.invalidateQueries({ queryKey }),
    ),
  ]);
}

export async function refreshSaveHistory(queryClient: QueryClient, clientId: string) {
  const query = { queryKey: applicationKeys.saveHistory(clientId) };
  await queryClient.cancelQueries(query);
  await queryClient.invalidateQueries(query);
}

export async function refreshWorkspaceEvidence(
  queryClient: QueryClient,
  client: ApplicationClient,
) {
  const keys = [
    applicationKeys.library(client.id),
    applicationKeys.preparedOpenOverview(client.id),
    applicationKeys.recentRetroArchPlay(client.id),
    applicationKeys.raChecks(client.id),
    ...relatedScanEvidenceKeys(client.id),
    applicationKeys.allIssues(client.id),
    applicationKeys.publicCatalog(client.id),
  ];
  // Replacement can remove prior records. Retire both cached and in-flight reads.
  await Promise.all(keys.map((queryKey) => queryClient.resetQueries({ queryKey })));
}

function useScanUpdates(client: ApplicationClient, queryClient: QueryClient) {
  useEffect(() => {
    if (client.environment === 'preview') return;
    let disposed = false;
    let stop: (() => void) | undefined;
    const refreshJobs = () =>
      queryClient.invalidateQueries({ queryKey: applicationKeys.scanActivity(client.id) });
    void client
      .watchScanUpdates((update) => {
        if (disposed) return;
        if (
          (update === null || update.state === 'completed') &&
          queryClient.isMutating({ mutationKey: scanMutationKey(client) }) === 0
        ) {
          void refreshScanEvidence(queryClient, client);
        } else {
          void refreshJobs();
        }
      })
      .then(
        (unsubscribe) => {
          if (disposed) unsubscribe();
          else {
            stop = unsubscribe;
            void refreshJobs();
          }
        },
        () => {
          // The scan list still refreshes on focus and while an attempt is running.
        },
      );
    return () => {
      disposed = true;
      stop?.();
    };
  }, [client, queryClient]);
}

function operationError(error: Error | null) {
  return error instanceof ApplicationError &&
    error.code === 'scan_cancelled' &&
    error.recordingCode === null
    ? null
    : error;
}

export function useFolderWatch(client: ApplicationClient) {
  const cache = useQueryClient();
  const queryKey = applicationKeys.folderWatch(client.id);
  const adapter = client.folderWatch;
  const status = useQuery({
    queryKey,
    queryFn: adapter ? adapter.read : skipToken,
    networkMode: 'always',
    refetchInterval: ({ state }) =>
      state.data?.state === 'watching' || state.data?.state === 'stopping' ? 2000 : false,
    retry: false,
  });
  const change = useMutation({
    mutationFn: ({ rootId, stop }: { rootId: string; stop: boolean }) => {
      if (!adapter) throw new Error('Automatic folder refresh requires the desktop app.');
      return stop ? adapter.stop(rootId) : adapter.start(rootId);
    },
    networkMode: 'always',
    onMutate: () => cache.cancelQueries({ queryKey, exact: true }),
    onSuccess: (next) => cache.setQueryData(queryKey, next),
    retry: false,
  });
  return { status, change };
}

/** Query owns application data; UI components do not keep parallel snapshot copies. */
export function useLibraryData(client: ApplicationClient) {
  const queryClient = useQueryClient();
  const library = useQuery(libraryOverviewQueryOptions(client));
  const inventoryFetching = useIsFetching({ queryKey: applicationKeys.library(client.id) }) > 0;
  const capabilities = useQuery(capabilitiesQueryOptions(client));
  const picker = useMutation(selectFolderMutationOptions(client, queryClient));
  const scan = useMutation(scanMutationOptions(client, queryClient));
  const reconcile = useMutation({
    mutationKey: scanMutationKey(client),
    mutationFn: async () => {
      if (!client.reconcileFolders) throw new Error('Folder scans require the desktop app.');
      return client.reconcileFolders();
    },
    networkMode: 'always',
    onSettled: () => refreshScanEvidence(queryClient, client),
    retry: false,
  });
  const retry = useMutation({
    mutationKey: scanMutationKey(client),
    mutationFn: (job: Pick<ScanJob, 'id' | 'rootPath'>) => client.retryScan(job.id),
    networkMode: 'always',
    onSettled: () => refreshScanEvidence(queryClient, client),
    retry: false,
  });
  const cancel = useMutation({
    mutationKey: [...applicationKeys.all(client.id), 'cancel-scan'],
    mutationFn: (jobId: string) => client.cancelScan(jobId),
    networkMode: 'always',
    onSettled: () =>
      queryClient.invalidateQueries({ queryKey: applicationKeys.scanActivity(client.id) }),
    retry: false,
  });
  const jobs = useQuery({
    queryKey: applicationKeys.scanActivity(client.id),
    queryFn: () => client.readScanActivity(),
    enabled: client.environment !== 'preview',
    networkMode: 'always',
    retry: false,
    refetchInterval: ({ state }) =>
      scan.isPending ||
      retry.isPending ||
      reconcile.isPending ||
      state.data?.latest?.state === 'running'
        ? 1000
        : false,
  });
  useScanUpdates(client, queryClient);
  const latestScan = jobs.data?.latest ?? undefined;
  const latestScanId = latestScan?.id;
  const latestScanState = latestScan?.state;
  const activeScan = latestScan?.state === 'running' ? latestScan : undefined;
  const completedAt = jobs.data?.lastCompletedAt;
  const shownScanAt = library.data?.lastScan?.completedAt;
  const hasInventory = library.data !== undefined;
  const writingScan = scan.isPending || retry.isPending || reconcile.isPending;
  useEffect(() => {
    if (!latestScanId || !latestScanState) return;
    const history = { queryKey: applicationKeys.scanHistory(client.id) };
    // Invalidation alone can reuse an unresolved first read from before the change.
    void queryClient.cancelQueries(history).then(() => queryClient.invalidateQueries(history));
  }, [client.id, latestScanId, latestScanState, queryClient]);
  useEffect(() => {
    if (hasInventory && completedAt && completedAt !== shownScanAt && !writingScan) {
      void refreshCopyEvidence(queryClient, client.id);
    }
  }, [client.id, completedAt, hasInventory, queryClient, shownScanAt, writingScan]);
  const busy = writingScan || picker.isPending || cancel.isPending || !!activeScan;
  const overview = library.data ?? emptyOverview;
  const rootIndex = useMemo(
    () => new Map(overview.roots.map(({ root }) => [root.id, root])),
    [overview.roots],
  );

  async function reload() {
    if (busy) return;
    scan.reset();
    reconcile.reset();
    picker.reset();
    retry.reset();
    cancel.reset();
    await Promise.all([
      refreshScanEvidence(queryClient, client),
      queryClient.invalidateQueries({ queryKey: applicationKeys.capabilities(client.id) }),
    ]);
  }

  return {
    library,
    overview,
    rootIndex,
    picker,
    scan,
    reconcile,
    cancel,
    retry,
    latestScan,
    activeScan,
    reload,
    reloadRead: () => refreshScanEvidence(queryClient, client),
    canScan: client.environment !== 'preview' && capabilities.data?.localInventory === true,
    androidLibrary: capabilities.data?.androidLibrary === true,
    ppssppPackage: capabilities.data?.ppssppPackage ?? null,
    raWebApiCredentials: capabilities.data?.raWebApiCredentials === true,
    loading: library.isPending,
    refreshing: inventoryFetching || capabilities.isFetching || jobs.isFetching,
    busy,
    busyRoot:
      activeScan?.rootPath ??
      (scan.isPending ? scan.variables?.rootPath : undefined) ??
      (retry.isPending ? retry.variables?.rootPath : undefined) ??
      null,
    // The library view owns read failures and retained-data warnings separately from actions.
    error:
      operationError(scan.error) ??
      operationError(reconcile.error) ??
      operationError(retry.error) ??
      cancel.error ??
      picker.error ??
      capabilities.error ??
      (hasInventory && !jobs.isFetching ? jobs.error : null),
  };
}
