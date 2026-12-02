import { IndeterminateProgress } from '@/components/ui/indeterminate-progress';
import { Button } from '@/components/ui/button';
import { useEffect, useRef, useState } from 'react';
import {
  Sheet,
  SheetTrigger,
  SheetContent,
  SheetTitle,
  SheetDescription,
  SheetClose,
} from './components/ui/sheet';
import { Outlet, useNavigate, useRouterState } from '@tanstack/react-router';
import { AlertCircle, ChevronRight, Info, Menu, Monitor, X } from 'lucide-react';
import { ApplicationNavigation } from './components/ApplicationNavigation';
import { ScanSummary } from './components/ScanSummary';
import { ApplicationContext } from './lib/application-context';
import { samplePreviewClient } from './lib/application-client';
import { useApplicationClient } from './lib/client-context';
import { useLibraryData } from './lib/library-queries';
import { errorMessage } from './lib/errors';
import { folderName } from './lib/format';

export function App() {
  const [previewSamples, setPreviewSamples] = useState(false);
  const [navigationOpen, setNavigationOpen] = useState(false);
  const [dismissedError, setDismissedError] = useState<string | null>(null);
  const [dismissedScan, setDismissedScan] = useState<string | null>(null);
  const navigationTriggerRef = useRef<HTMLButtonElement>(null);
  const navigationCloseRef = useRef<HTMLButtonElement>(null);
  const mainRef = useRef<HTMLElement>(null);
  const navigate = useNavigate();
  const pathname = useRouterState({ select: (state) => state.location.pathname });
  const initialClient = useApplicationClient();
  const native = initialClient.environment === 'native';
  const preview = initialClient.environment === 'preview';
  const client = preview && previewSamples ? samplePreviewClient : initialClient;
  const data = useLibraryData(client);
  const { snapshot, loading, busy, busyRoot, canScan } = data;
  const currentError = data.error ? errorMessage(data.error) : null;
  const visibleError = currentError === dismissedError ? null : currentError;
  const scanKey = snapshot.lastScan
    ? `${snapshot.lastScan.rootId}:${snapshot.lastScan.completedAt}`
    : null;
  const scanReport = !busyRoot && scanKey !== dismissedScan ? snapshot.lastScan : null;
  const pageTitle =
    pathname === '/library' ? 'Library' : pathname === '/roadmap' ? 'What’s next' : 'Workspace';

  useEffect(() => {
    const desktopQuery = window.matchMedia('(min-width: 761px)');
    const closeOnDesktop = () => {
      if (desktopQuery.matches) setNavigationOpen(false);
    };
    desktopQuery.addEventListener('change', closeOnDesktop);
    return () => desktopQuery.removeEventListener('change', closeOnDesktop);
  }, []);

  async function refresh() {
    if (busy) return;
    setDismissedError(null);
    setDismissedScan(null);
    await data.reload();
  }

  async function scanFolder(path: string) {
    if (!canScan || busy) return;
    setDismissedError(null);
    setDismissedScan(null);
    try {
      const report = await data.scan.mutateAsync(path);
      await navigate({ to: '/library', search: { folder: report.rootId } });
    } catch {
      // Query owns the error and the refreshed inventory; the layout presents them.
    }
  }

  async function addFolder() {
    if (!canScan || busy) return;
    setDismissedError(null);
    try {
      const path = await data.picker.mutateAsync();
      if (path) await scanFolder(path);
    } catch {
      // The folder-picker mutation exposes the failure through the same error view.
    }
  }

  function exploreSamples() {
    if (!preview) return;
    setPreviewSamples(true);
    void navigate({ to: '/library', search: {} });
  }

  function leaveSamples() {
    setPreviewSamples(false);
    void navigate({ to: '/library', search: {} });
  }

  const context = {
    client,
    data,
    addFolder,
    scanFolder,
    refresh,
    exploreSamples,
    showLastScan: () => setDismissedScan(null),
  };
  return (
    <ApplicationContext.Provider value={context}>
      <Sheet open={navigationOpen} onOpenChange={setNavigationOpen}>
        <div className="app-shell">
          <a
            className="skip-link"
            href="#main-content"
            onClick={(event) => {
              event.preventDefault();
              mainRef.current?.focus();
            }}
          >
            Skip to main content
          </a>
          <aside className="sidebar desktop-sidebar" aria-label="Application navigation">
            <ApplicationNavigation onNavigate={() => setNavigationOpen(false)} />
          </aside>
          <div className="workspace">
            <header className="topbar">
              <div className="breadcrumb">
                <SheetTrigger
                  ref={navigationTriggerRef}
                  render={<Button variant="ghost" className="mobile-menu" />}
                  aria-label="Open navigation"
                >
                  <Menu size={21} />
                </SheetTrigger>
                <span>Workspace</span>
                <ChevronRight size={14} />
                <strong>{pageTitle}</strong>
              </div>
              <div className="environment-label">
                <Monitor size={16} />
                {native
                  ? 'Desktop application'
                  : preview
                    ? 'Browser preview'
                    : 'Component scenario'}
              </div>
            </header>
            {preview && (
              <div
                className={`preview-banner ${client.samples ? 'showing-samples' : ''}`}
                role="note"
              >
                <Info size={17} />
                <p>
                  {client.samples ? (
                    <>
                      <strong>Sample library.</strong> These files and fingerprints are synthetic.
                    </>
                  ) : (
                    <>
                      You’re viewing the interface in a browser. Folder scanning needs the desktop
                      app.
                    </>
                  )}
                </p>
                <Button
                  variant="unstyled"
                  type="button"
                  onClick={client.samples ? leaveSamples : exploreSamples}
                >
                  {client.samples ? 'Exit samples' : 'Explore sample library'}
                </Button>
              </div>
            )}
            {client.environment === 'fixture' && (
              <div className="preview-banner showing-samples" role="note">
                <Info size={17} />
                <p>
                  <strong>Development scenario.</strong> Synthetic data through an isolated
                  application client. No native commands are called.
                </p>
              </div>
            )}
            <main ref={mainRef} id="main-content" className="main-content" tabIndex={-1}>
              {visibleError && (
                <div className="message error-message" role="alert">
                  <AlertCircle size={20} />
                  <div>
                    <strong>We couldn’t finish that operation</strong>
                    <p>{visibleError}</p>
                  </div>
                  <Button
                    variant="secondary"
                    type="button"
                    onClick={() => void refresh()}
                    disabled={loading || busy}
                  >
                    Reload library
                  </Button>
                  <Button
                    variant="ghost"
                    type="button"
                    onClick={() => setDismissedError(currentError)}
                    aria-label="Dismiss error"
                  >
                    <X size={18} />
                  </Button>
                </div>
              )}
              {busyRoot && (
                <div className="message scan-message" role="status" aria-live="polite">
                  <IndeterminateProgress label="Scanning local files" />
                  <div>
                    <strong>Scanning {folderName(busyRoot)}…</strong>
                    <p>Reading your files in place. Larger collections can take a little longer.</p>
                  </div>
                </div>
              )}
              {scanReport && (
                <ScanSummary report={scanReport} onDismiss={() => setDismissedScan(scanKey)} />
              )}
              <Outlet />
            </main>
            <footer className="workspace-footer">
              <span>Independent RetroAchievements companion</span>
              <span>Local first. Originals preserved.</span>
            </footer>
          </div>
        </div>
        <SheetContent
          side="left"
          className="sidebar mobile-sidebar"
          overlayClassName="navigation-scrim"
          showCloseButton={false}
          initialFocus={navigationCloseRef}
          finalFocus={navigationTriggerRef}
        >
          <SheetTitle className="sr-only">Application navigation</SheetTitle>
          <SheetDescription className="sr-only">
            Browse your library, saved folders, and planned features.
          </SheetDescription>
          <ApplicationNavigation
            onNavigate={() => setNavigationOpen(false)}
            closeButton={
              <SheetClose
                ref={navigationCloseRef}
                render={<Button variant="ghost" className="mobile-nav-close" />}
                aria-label="Close navigation"
              >
                <X size={20} />
              </SheetClose>
            }
          />
        </SheetContent>
      </Sheet>
    </ApplicationContext.Provider>
  );
}
