import { useQuery } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import {
  Archive,
  BookOpen,
  Compass,
  Folder,
  FolderPlus,
  Gamepad2,
  HardDrive,
  House,
  KeyRound,
  Library,
  Route,
  Terminal,
} from 'lucide-react';
import type { ComponentProps, ReactNode } from 'react';

import { Button } from '@/components/ui/button';

import packageInfo from '../../package.json';
import { useApplication } from '../lib/application-context';
import { displayPath, folderName } from '../lib/format';
import { capabilitiesQueryOptions } from '../lib/library-queries';
import { AppearanceSettings } from './AppearanceSettings';
import { Brand } from './Brand';
import { SpoilerSettings } from './SpoilerSettings';

interface Props {
  appearance: ComponentProps<typeof AppearanceSettings>;
  onNavigate: () => void;
  closeButton?: ReactNode;
  inputHint?: ReactNode;
}

export function ApplicationNavigation({ appearance, onNavigate, closeButton, inputHint }: Props) {
  const { client, data, addFolder } = useApplication();
  const { library, overview, canScan, busy, loading } = data;
  const capabilities = useQuery(capabilitiesQueryOptions(client));
  return (
    <>
      <div className="brand-row">
        <Brand />
        {closeButton}
      </div>
      {inputHint}
      <nav className="primary-navigation" aria-label="Main">
        <Link
          to="/home"
          className="nav-item"
          activeOptions={{ exact: true }}
          activeProps={{ className: 'active' }}
          onClick={onNavigate}
        >
          <House size={20} />
          <span>Home</span>
        </Link>
        <Link
          to="/discover"
          search={{}}
          className="nav-item"
          activeOptions={{ exact: true, includeSearch: false }}
          activeProps={{ className: 'active' }}
          onClick={onNavigate}
        >
          <Compass size={20} />
          <span>Discover</span>
        </Link>
        <Link
          to="/library"
          search={{}}
          className="nav-item"
          activeOptions={{ exact: true, includeSearch: false }}
          activeProps={{ className: 'active' }}
          onClick={onNavigate}
        >
          <Library size={20} />
          <span>Library</span>
          {overview.counts.files > 0 && <span className="nav-count">{overview.counts.files}</span>}
        </Link>
        <Link
          to="/emulators"
          className="nav-item"
          activeOptions={{ exact: true }}
          activeProps={{ className: 'active' }}
          onClick={onNavigate}
        >
          <Gamepad2 size={20} />
          <span>Emulators</span>
        </Link>
        {data.raWebApiCredentials && (
          <Link
            to="/retroachievements"
            className="nav-item"
            activeOptions={{ exact: true }}
            activeProps={{ className: 'active' }}
            onClick={onNavigate}
          >
            <KeyRound size={20} />
            <span>
              Retro
              <wbr />
              Achievements
            </span>
          </Link>
        )}
        <Link
          to="/recovery"
          className="nav-item"
          activeOptions={{ exact: true }}
          activeProps={{ className: 'active' }}
          onClick={onNavigate}
        >
          <Archive size={20} />
          <span>Recovery</span>
        </Link>
        {!data.androidLibrary && (client.environment !== 'native' || canScan) && (
          <Link
            to="/guides"
            search={{}}
            className="nav-item"
            activeOptions={{ exact: true, includeSearch: false }}
            activeProps={{ className: 'active' }}
            onClick={onNavigate}
          >
            <BookOpen size={20} />
            <span>Guides</span>
          </Link>
        )}
        <Link
          to="/roadmap"
          className="nav-item"
          activeOptions={{ exact: true, includeSearch: false }}
          activeProps={{ className: 'active' }}
          onClick={onNavigate}
        >
          <Route size={20} />
          <span>What’s next</span>
        </Link>
      </nav>
      {!data.androidLibrary && (
        <div className="folder-navigation">
          <div className="sidebar-section-title">
            <h2>Your folders</h2>
            <Button
              variant="ghost"
              type="button"
              onClick={() => {
                onNavigate();
                addFolder();
              }}
              aria-label="Add a library folder"
              disabled={!canScan || busy || loading}
            >
              <FolderPlus size={17} />
            </Button>
          </div>
          {overview.roots.length === 0 ? (
            <p className="no-folders">
              {library.data === undefined
                ? loading
                  ? 'Loading your folders…'
                  : 'Your folders could not be loaded.'
                : 'Folders you add will appear here.'}
            </p>
          ) : (
            <nav aria-label="Library folders">
              {overview.roots.map(({ root, counts }) => (
                <Link
                  to="/library"
                  search={{ folder: root.id }}
                  key={root.id}
                  className="folder-nav-item"
                  activeOptions={{ includeSearch: true }}
                  activeProps={{ className: 'active' }}
                  title={displayPath(root.path)}
                  onClick={onNavigate}
                >
                  <Folder size={16} />
                  <span>{folderName(root.path)}</span>
                  <span>{counts.files}</span>
                </Link>
              ))}
            </nav>
          )}
        </div>
      )}
      <div className="sidebar-bottom">
        <AppearanceSettings {...appearance} />
        {/* Memories are the first Blind consumer, so the setting appears where they do. */}
        {client.blindMode && client.memories && capabilities.data?.localInventory && (
          <SpoilerSettings clientId={client.id} service={client.blindMode} />
        )}
        <div className="storage-note">
          <HardDrive size={18} />
          <div>
            <strong>{client.samples ? 'Sample collection' : 'On this device'}</strong>
            <span>{client.samples ? 'Synthetic, temporary data' : 'Private by default'}</span>
          </div>
        </div>
        <div className="cli-note">
          <Terminal size={15} />
          <span>Use RADen in your terminal</span>
          <code>raden</code>
        </div>
        <div className="version-line">
          <span>RAbbitDen {packageInfo.version}</span>
          <span>Development</span>
        </div>
      </div>
    </>
  );
}
