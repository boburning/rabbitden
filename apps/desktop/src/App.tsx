import { Outlet, useRouterState } from '@tanstack/react-router';
import { ChevronRight, Info, Menu, Monitor, X } from 'lucide-react';
import { useEffect, useLayoutEffect, useRef, useState } from 'react';

import { Button } from '@/components/ui/button';

import { ApplicationNavigation } from './components/ApplicationNavigation';
import { ApplicationStatus } from './components/ApplicationStatus';
import {
  Sheet,
  SheetTrigger,
  SheetContent,
  SheetTitle,
  SheetDescription,
  SheetClose,
} from './components/ui/sheet';
import { WorkspaceSearch } from './components/WorkspaceSearch';
import { ApplicationContext, useApplicationController } from './lib/application-context';
import { useControllerNavigation } from './lib/use-controller-navigation';

const storageKey = 'rabbitden.color-scheme';

type Appearance = 'system' | 'light' | 'dark';

function readAppearance(): Appearance {
  try {
    const saved = localStorage.getItem(storageKey);
    if (saved === 'light' || saved === 'dark') return saved;
  } catch {
    // The system scheme is available if WebView storage is disabled.
  }
  return 'system';
}

function useAppearance() {
  const [value, setValue] = useState(readAppearance);
  const [saveFailed, setSaveFailed] = useState(false);

  useLayoutEffect(() => {
    const scheme = document.querySelector<HTMLMetaElement>('meta[name="color-scheme"]');
    if (scheme) scheme.content = value === 'system' ? 'light dark' : value;
  }, [value]);

  useEffect(() => {
    const synchronize = (event: StorageEvent) => {
      if (event.key === storageKey || event.key === null) {
        setValue(readAppearance());
        setSaveFailed(false);
      }
    };
    window.addEventListener('storage', synchronize);
    return () => window.removeEventListener('storage', synchronize);
  }, []);

  function save(next: string) {
    if (next !== 'system' && next !== 'light' && next !== 'dark') return;
    try {
      if (next === 'system') localStorage.removeItem(storageKey);
      else localStorage.setItem(storageKey, next);
      setValue(next);
      setSaveFailed(false);
    } catch {
      setSaveFailed(true);
    }
  }

  return { value, save, saveFailed };
}

function readAppearanceFlag(storageKey: string) {
  try {
    return localStorage.getItem(storageKey) === 'true';
  } catch {
    return undefined;
  }
}

function useAppearanceFlag(storageKey: string, attribute: string) {
  const [enabled, setEnabled] = useState(() => readAppearanceFlag(storageKey) ?? false);
  const [saveFailed, setSaveFailed] = useState(false);

  useLayoutEffect(() => {
    const root = document.documentElement;
    root.toggleAttribute(attribute, enabled);
    return () => root.removeAttribute(attribute);
  }, [attribute, enabled]);

  useEffect(() => {
    const synchronize = (event: StorageEvent) => {
      if (event.key === storageKey || event.key === null) {
        const saved = readAppearanceFlag(storageKey);
        if (saved === undefined) return;
        setEnabled(saved);
        setSaveFailed(false);
      }
    };
    window.addEventListener('storage', synchronize);
    return () => window.removeEventListener('storage', synchronize);
  }, [storageKey]);

  function save(next: boolean) {
    try {
      if (next) localStorage.setItem(storageKey, 'true');
      else localStorage.removeItem(storageKey);
      setEnabled(next);
      setSaveFailed(false);
    } catch {
      setSaveFailed(true);
    }
  }

  return { enabled, save, saveFailed };
}

function pageFocusTarget(main: HTMLElement | null) {
  return main?.querySelector<HTMLElement>('h1[tabindex="-1"]') ?? main;
}

export function App() {
  const [navigationOpen, setNavigationOpen] = useState(false);
  const colorScheme = useAppearance();
  const reduceMotion = useAppearanceFlag('rabbitden.reduce-motion', 'data-reduce-motion');
  const increaseContrast = useAppearanceFlag(
    'rabbitden.increase-contrast',
    'data-increase-contrast',
  );
  const largerText = useAppearanceFlag('rabbitden.larger-text', 'data-larger-text');
  const compactFileRows = useAppearanceFlag(
    'rabbitden.compact-file-rows',
    'data-compact-file-rows',
  );
  const navigationTriggerRef = useRef<HTMLButtonElement>(null);
  const navigationCloseRef = useRef<HTMLButtonElement>(null);
  const navigationDrawerRef = useRef<HTMLDivElement>(null);
  const shellRef = useRef<HTMLDivElement>(null);
  const mainRef = useRef<HTMLElement>(null);
  const controllerConnected = useControllerNavigation(
    shellRef,
    navigationDrawerRef,
    navigationCloseRef,
  );
  const pathname = useRouterState({
    select: ({ location, resolvedLocation }) => (resolvedLocation ?? location).pathname,
  });
  const previousPathname = useRef(pathname);
  const drawerPathname = useRef(pathname);
  const drawerOwnsFocus = useRef(false);
  const pageTitle = useRouterState({
    select: ({ matches, location }) => {
      const match = matches.at(-1);
      return match?.pathname === location.pathname
        ? (match.staticData.pageTitle ?? 'Page')
        : 'Page';
    },
  });
  const showScanReport = useRouterState({
    select: ({ matches }) =>
      !matches.some(
        (match) => match.routeId === '/recovery' || match.routeId === '/retroachievements',
      ),
  });
  const application = useApplicationController();
  const { client, exploreSamples, leaveSamples } = application;
  const native = client.environment === 'native';
  const preview = client.environment === 'preview';
  const appearance = {
    colorScheme,
    reduceMotion,
    increaseContrast,
    largerText,
    ...(application.data.canScan || preview ? { compactFileRows } : {}),
  };

  useLayoutEffect(() => {
    if (previousPathname.current === pathname) return;
    previousPathname.current = pathname;
    if (navigationOpen) {
      setNavigationOpen(false);
      return;
    }
    if (!drawerOwnsFocus.current) {
      pageFocusTarget(mainRef.current)?.focus({ preventScroll: true });
    }
  }, [navigationOpen, pathname]);

  useEffect(() => {
    document.title = `${pageTitle} | RAbbitDen`;
  }, [pageTitle]);

  useEffect(() => {
    const main = mainRef.current;
    const revealHeading = ({ target }: FocusEvent) => {
      if (target instanceof HTMLElement && target.matches('h1[tabindex="-1"]')) {
        target.scrollIntoView({ block: 'nearest' });
      }
    };
    main?.addEventListener('focusin', revealHeading);
    return () => main?.removeEventListener('focusin', revealHeading);
  }, []);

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
      <Sheet
        open={navigationOpen}
        onOpenChange={(open) => {
          if (open) {
            drawerPathname.current = pathname;
            drawerOwnsFocus.current = true;
          }
          setNavigationOpen(open);
        }}
        onOpenChangeComplete={(open) => {
          if (!open) drawerOwnsFocus.current = false;
        }}
      >
        <div ref={shellRef} className="app-shell">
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
            <ApplicationNavigation
              appearance={appearance}
              onNavigate={() => setNavigationOpen(false)}
            />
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
                  // WebKitGTK exposes buttons with a popup hint as combo boxes.
                  aria-haspopup={undefined}
                >
                  <Menu size={21} />
                </SheetTrigger>
                <span>RAbbitDen</span>
                <ChevronRight size={14} />
                <strong>{pageTitle}</strong>
              </div>
              <div className="topbar-actions">
                {!application.data.androidLibrary && (!native || application.data.canScan) && (
                  <WorkspaceSearch
                    key={client.id}
                    navigationOpen={navigationOpen}
                    focusPage={() => pageFocusTarget(mainRef.current)?.focus()}
                  />
                )}
                <div className="environment-label">
                  <Monitor size={16} />
                  {native
                    ? application.data.androidLibrary
                      ? 'Android'
                      : 'Desktop'
                    : preview
                      ? 'Preview'
                      : 'Scenario'}
                </div>
              </div>
            </header>
            <p className="controller-hint" role="status">
              {controllerConnected &&
                'Controller connected. D-pad to move, bottom button to select.'}
            </p>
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
                    <>This is a browser preview. To scan folders, open the desktop app.</>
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
              {!application.data.androidLibrary && (
                <ApplicationStatus showScanReport={showScanReport} />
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
          ref={navigationDrawerRef}
          side="left"
          className="sidebar mobile-sidebar"
          overlayClassName="navigation-scrim"
          showCloseButton={false}
          initialFocus={navigationCloseRef}
          finalFocus={() => {
            const trigger = navigationTriggerRef.current;
            if (drawerPathname.current === pathname && trigger?.getClientRects().length) {
              return trigger;
            }
            return pageFocusTarget(mainRef.current);
          }}
        >
          <SheetTitle className="sr-only">Application navigation</SheetTitle>
          <SheetDescription className="sr-only">
            Browse your library, saved folders, and planned features.
          </SheetDescription>
          <ApplicationNavigation
            appearance={appearance}
            onNavigate={() => setNavigationOpen(false)}
            inputHint={
              controllerConnected && (
                <p className="controller-hint controller-hint-drawer">
                  D-pad to move, bottom button to select, right button to close.
                </p>
              )
            }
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
