import { isTauri } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';
import type {
  Capabilities,
  LibraryOverview,
  LibraryPage,
  LibraryPageRequest,
  ScanIssuePage,
  ScanIssuePageRequest,
  ScanJob,
  ScanReport,
  ScanUpdate,
} from '@rabbitden/contracts';
import { commands, events, type CommandError } from '@rabbitden/contracts/native';
import { ApplicationError } from './errors';

export const isDesktop = isTauri();

type CommandOutcome<T> = { status: 'ok'; data: T } | { status: 'error'; error: CommandError };

/** A native framework rejection is not guaranteed to match the Rust error type. */
function isApplicationError(error: unknown): error is CommandError {
  return (
    !!error &&
    typeof error === 'object' &&
    'kind' in error &&
    error.kind === 'application' &&
    'code' in error &&
    typeof error.code === 'string' &&
    'recordingCode' in error &&
    (error.recordingCode === null || typeof error.recordingCode === 'string') &&
    'message' in error &&
    typeof error.message === 'string'
  );
}

function unwrapCommand<T>(result: CommandOutcome<T>): T {
  if (result.status === 'ok') return result.data;
  if (isApplicationError(result.error)) throw new ApplicationError(result.error);
  throw new Error('The native command could not be completed.', { cause: result.error });
}

export async function getLibraryOverview(): Promise<LibraryOverview> {
  return unwrapCommand(await commands.getLibraryOverview());
}

export async function getLibraryPage(request: LibraryPageRequest): Promise<LibraryPage> {
  return unwrapCommand(await commands.getLibraryPage(request));
}

export async function getScanIssues(request: ScanIssuePageRequest): Promise<ScanIssuePage> {
  return unwrapCommand(await commands.getScanIssues(request));
}

export function getCapabilities(): Promise<Capabilities> {
  return commands.getCapabilities();
}

export async function scanLibrary(rootPath: string): Promise<ScanReport> {
  return unwrapCommand(await commands.scanLibrary(rootPath));
}

export async function getScanJobs(): Promise<ScanJob[]> {
  return unwrapCommand(await commands.getScanJobs());
}

export async function cancelScan(jobId: string): Promise<ScanJob> {
  return unwrapCommand(await commands.cancelScan(jobId));
}

export async function retryScan(jobId: string): Promise<ScanReport> {
  return unwrapCommand(await commands.retryScan(jobId));
}

export async function watchScanUpdates(handler: (update: ScanUpdate | null) => void) {
  const unlisten = await events.scanProgressChanged.listen(({ payload }) => handler(payload));
  return () => {
    void Promise.resolve(unlisten()).catch(() => undefined);
  };
}

export async function chooseFolder(): Promise<string | null> {
  const result = await open({
    directory: true,
    multiple: false,
    title: 'Add a folder to RAbbitDen',
  });
  return typeof result === 'string' ? result : null;
}
