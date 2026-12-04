import { FolderOpen, FolderPlus, ShieldCheck } from 'lucide-react';

import { Button } from '@/components/ui/button';

interface Props {
  hasFolders: boolean;
  browser: boolean;
  canScan: boolean;
  busy: boolean;
  onExplore: () => void;
  onAddFolder: () => void;
}

export function EmptyLibrary({
  hasFolders,
  browser,
  canScan,
  busy,
  onExplore,
  onAddFolder,
}: Props) {
  return (
    <div className="first-run">
      <section className="empty-library">
        <div className="empty-folder">
          <FolderOpen size={58} strokeWidth={1.15} />
        </div>
        <h2>{hasFolders ? 'No files found yet' : 'Add your first folder'}</h2>
        <p>
          {hasFolders
            ? 'Your folders are saved. Add another folder or rescan after you add files.'
            : 'Choose a folder to record its files, their locations, and changes found during scans.'}
        </p>
        {browser ? (
          <Button type="button" variant="default" onClick={onExplore}>
            Explore sample library
          </Button>
        ) : (
          <Button type="button" variant="default" onClick={onAddFolder} disabled={!canScan || busy}>
            <FolderPlus size={18} />
            {hasFolders ? 'Add another folder' : 'Choose your first folder'}
          </Button>
        )}
        <span className="quiet-note">
          {browser
            ? 'This preview uses synthetic files. It does not read files from your device.'
            : 'Your original files stay in place.'}
        </span>
      </section>
      <aside className="first-run-guide">
        <h2>How the library works</h2>
        <ol className="getting-started">
          <li>
            <span className="step-number">1</span>
            <div>
              <h3>Add a folder</h3>
              <p>Choose a folder of files you own. You can add more folders later.</p>
            </div>
          </li>
          <li>
            <span className="step-number">2</span>
            <div>
              <h3>Build your inventory</h3>
              <p>
                RAbbitDen reads file information and creates a fingerprint without moving or
                changing your files.
              </p>
            </div>
          </li>
          <li>
            <span className="step-number">3</span>
            <div>
              <h3>Review your files</h3>
              <p>
                Browse your files and see what is present or missing. In the desktop app, select a
                NES/Famicom file in iNES format to check it against imported RetroAchievements data.
              </p>
            </div>
          </li>
        </ol>
        <div className="local-promise">
          <ShieldCheck size={20} />
          <p>
            <strong>Stored on your device.</strong>
            <span>No account is needed to organize your collection.</span>
          </p>
        </div>
      </aside>
    </div>
  );
}
