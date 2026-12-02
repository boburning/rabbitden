import { Button } from '@/components/ui/button';
import { FolderOpen, FolderPlus, ShieldCheck } from 'lucide-react';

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
        <h2>{hasFolders ? 'No files found yet' : 'Make room for your collection'}</h2>
        <p>
          {hasFolders
            ? 'Your folders are saved. Add another folder or rescan after you add files.'
            : 'Choose a folder and RAbbitDen will remember your files, where they live, and when they change.'}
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
            ? 'A preview with synthetic files. Nothing is read from your device.'
            : 'Your originals stay exactly where they are.'}
        </span>
      </section>
      <aside className="first-run-guide">
        <h2>A clear starting point</h2>
        <ol className="getting-started">
          <li>
            <span className="step-number">1</span>
            <div>
              <h3>Add a folder</h3>
              <p>Start with a collection you already own. Add more folders whenever you need.</p>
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
              <h3>Know what’s here</h3>
              <p>
                Browse your files and see what is present or missing. RetroAchievements matching
                comes next.
              </p>
            </div>
          </li>
        </ol>
        <div className="local-promise">
          <ShieldCheck size={20} />
          <p>
            <strong>Yours, on your device.</strong>
            <span>No account is needed to organize your collection.</span>
          </p>
        </div>
      </aside>
    </div>
  );
}
