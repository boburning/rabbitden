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
import { Outlet, useRouterState } from '@tanstack/react-router';
import { ChevronRight, Info, Menu, Monitor, X } from 'lucide-react';
import { ApplicationNavigation } from './components/ApplicationNavigation';
import { ApplicationStatus } from './components/ApplicationStatus';
import { ApplicationContext, useApplicationController } from './lib/application-context';

export function App() {
  const [navigationOpen, setNavigationOpen] = useState(false);
  const navigationTriggerRef = useRef<HTMLButtonElement>(null);
  const navigationCloseRef = useRef<HTMLButtonElement>(null);
  const mainRef = useRef<HTMLElement>(null);
  const pageTitle = useRouterState({
    select: ({ matches, location }) => {
      const match = matches.at(-1);
      return match?.pathname === location.pathname
        ? (match.staticData.pageTitle ?? 'Workspace')
        : 'Workspace';
    },
  });
  const showScanReport = useRouterState({
    select: ({ matches }) => !matches.some((match) => match.routeId === '/recovery'),
  });
  const application = useApplicationController();
  const { client, exploreSamples, leaveSamples } = application;
  const native = client.environment === 'native';
  const preview = client.environment === 'preview';

  useEffect(() => {
    const desktopQuery = window.matchMedia('(min-width: 761px)');
    const closeOnDesktop = () => {
      if (desktopQuery.matches) setNavigationOpen(false);
    };
    desktopQuery.addEventListener('change', closeOnDesktop);
    return () => desktopQuery.removeEventListener('change', closeOnDesktop);
  }, []);

  return (
    <ApplicationContext.Provider value={application}>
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
                  render={
                    <Button variant="ghost" className="mobile-menu" aria-label="Open navigation" />
                  }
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
              <ApplicationStatus showScanReport={showScanReport} />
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
                render={
                  <Button
                    variant="ghost"
                    className="mobile-nav-close"
                    aria-label="Close navigation"
                  />
                }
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
