import type { Capabilities, LibrarySnapshot, ScanReport } from '@rabbitden/contracts';
import { chooseFolder, getCapabilities, getLibrary, isDesktop, scanLibrary } from './native';
import { emptyLibrary } from './library-state';
import { sampleLibrary } from './samples';

/** The frontend depends on this application contract, not a transport or database. */
export interface ApplicationClient {
  readonly id: string;
  readonly environment: 'native' | 'preview' | 'fixture';
  readonly samples: boolean;
  readLibrary(): Promise<LibrarySnapshot>;
  readCapabilities(): Promise<Capabilities>;
  selectFolder(): Promise<string | null>;
  scanFolder(rootPath: string): Promise<ScanReport>;
}

export const nativeClient: ApplicationClient = {
  id: 'native',
  environment: 'native',
  samples: false,
  readLibrary: getLibrary,
  readCapabilities: getCapabilities,
  selectFolder: chooseFolder,
  scanFolder: scanLibrary,
};

const previewCapabilities: Capabilities = {
  localInventory: false,
  raIdentification: false,
  accountSync: false,
  emulatorLaunch: false,
  patching: false,
  creatorStudio: false,
  offlineProxy: false,
};

/** Read-only fixtures are replaceable without adding a second native implementation. */
export function createFixtureClient(
  id: string,
  snapshot: LibrarySnapshot,
  samples = false,
): ApplicationClient {
  return {
    id,
    environment: 'preview',
    samples,
    readLibrary: async () => structuredClone(snapshot),
    readCapabilities: async () => ({ ...previewCapabilities }),
    selectFolder: async () => {
      throw new Error(
        'Choose a folder in the desktop application. Browser previews cannot scan your device.',
      );
    },
    scanFolder: async () => {
      throw new Error('Scanning requires the desktop application. Preview files are synthetic.');
    },
  };
}

export const emptyPreviewClient = createFixtureClient('preview-empty', emptyLibrary);
export const samplePreviewClient = createFixtureClient('preview-samples', sampleLibrary(), true);
export const defaultClient = isDesktop ? nativeClient : emptyPreviewClient;
