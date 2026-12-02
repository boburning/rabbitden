import { Button } from '@/components/ui/button';
import type { ReactNode } from 'react';
import { Link, useRouterState, useSearch } from '@tanstack/react-router';
import { Folder, FolderPlus, HardDrive, Library, Route, Terminal } from 'lucide-react';
import { Brand } from './Brand';
import { useApplication } from '../lib/application-context';
import { folderName } from '../lib/format';
import packageInfo from '../../package.json';

interface Props {
  onNavigate: () => void;
  closeButton?: ReactNode;
}

export function ApplicationNavigation({ onNavigate, closeButton }: Props) {
  const { client, data, addFolder } = useApplication();
  const { snapshot, indexes, canScan, busy, loading } = data;
  const pathname = useRouterState({ select: (state) => state.location.pathname });
  const search = useSearch({ strict: false });
  const inLibrary = pathname === '/library';
  return (
    <>
      <div className="brand-row">
        <Brand />
        {closeButton}
      </div>
      <nav className="primary-navigation" aria-label="Main">
        <Link
          to="/library"
          search={{}}
          className={inLibrary ? 'nav-item active' : 'nav-item'}
          onClick={onNavigate}
          aria-current={inLibrary ? 'page' : undefined}
        >
          <Library size={20} />
          <span>Library</span>
          {snapshot.entries.length > 0 && (
            <span className="nav-count">{snapshot.entries.length}</span>
          )}
        </Link>
        <Link
          to="/roadmap"
          className={pathname === '/roadmap' ? 'nav-item active' : 'nav-item'}
          onClick={onNavigate}
          aria-current={pathname === '/roadmap' ? 'page' : undefined}
        >
          <Route size={20} />
          <span>What’s next</span>
        </Link>
      </nav>
      <div className="folder-navigation">
        <div className="sidebar-section-title">
          <h2>Your folders</h2>
          <Button
            variant="ghost"
            type="button"
            onClick={() => {
              onNavigate();
              void addFolder();
            }}
            aria-label="Add a library folder"
            disabled={!canScan || busy || loading}
          >
            <FolderPlus size={17} />
          </Button>
        </div>
        {snapshot.roots.length === 0 ? (
          <p className="no-folders">Folders you add will appear here.</p>
        ) : (
          <nav aria-label="Library folders">
            {snapshot.roots.map((root) => (
              <Link
                to="/library"
                search={{ folder: root.id }}
                key={root.id}
                className={`folder-nav-item ${inLibrary && search.folder === root.id ? 'active' : ''}`}
                title={root.path}
                onClick={onNavigate}
                aria-current={inLibrary && search.folder === root.id ? 'true' : undefined}
              >
                <Folder size={16} />
                <span>{folderName(root.path)}</span>
                <span>{indexes.rootCounts.get(root.id) ?? 0}</span>
              </Link>
            ))}
          </nav>
        )}
      </div>
      <div className="sidebar-bottom">
        <div className="storage-note">
          <HardDrive size={18} />
          <div>
            <strong>{client.samples ? 'Sample collection' : 'On this device'}</strong>
            <span>{client.samples ? 'Synthetic, temporary data' : 'Private by default'}</span>
          </div>
        </div>
        <div className="cli-note">
          <Terminal size={15} />
          <span>Also at home in your terminal</span>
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
