import * as DropdownMenu from '@radix-ui/react-dropdown-menu';
import { useQuery } from '@tanstack/react-query';
import { BookOpen, Heart, IdCard, Info, LogOut, Megaphone, MessageSquare, Settings, ShieldCheck, WifiOff, Wrench } from 'lucide-react';
import { lazy, Suspense, useEffect, useState } from 'react';
import { NavLink, Outlet, useMatch, useNavigate } from 'react-router-dom';
import { APP_NAME, DISCORD_URL } from './brand';
import { CommitStamp } from './CommitStamp';
import { api } from './connection';
import { useT, type MessageKey } from './i18n';
import type { ReleaseNotes } from '../core/util/releaseNotes';
import { useServerInfo } from './queries';
import { Avatar } from './social/Avatar';
import { LobbyButton } from './social/LobbyButton';
import { TableJoinWatch } from './social/TableJoinWatch';
import { useImportSheet } from './stores/importSheet';
import { useLobby } from './stores/lobby';
import { useSettings } from './stores/settings';
import { useSession } from './stores/session';
import { useShellUi } from './stores/shellUi';
import { Toaster } from './ui/Toaster';
import { IconButton } from './ui/Button';
import { DiscordMark } from './ui/DiscordMark';
import { Mark } from './ui/Mark';
import { Stitch } from './ui/Stitch';
import { TableLightScope } from './ui/cardTreatments/TableLightScope';
import styles from './AppShell.module.css';

const NAV: { to: string; label: MessageKey; end?: boolean }[] = [
  { to: '/', label: 'shell.nav.play', end: true },
  { to: '/decks', label: 'shell.nav.decks' },
  { to: '/events', label: 'shell.nav.events' },
  { to: '/tables', label: 'shell.nav.tables' },
  { to: '/career', label: 'shell.nav.career' },
  { to: '/collection', label: 'shell.nav.collection' },
  { to: '/train', label: 'shell.nav.train' },
  { to: '/history', label: 'shell.nav.history' },
];

// the import sheet loads the first time it opens, then stays mounted so it can animate out
const ImportSheet = lazy(() => import('./decks/import/ImportSheet').then((module) => ({ default: module.ImportSheet })));

// the lobby drawer and profiles load the first time they open
const LobbyDrawer = lazy(() => import('./social/LobbyDrawer').then((module) => ({ default: module.LobbyDrawer })));
const ProfileDialog = lazy(() => import('./social/ProfileDialog').then((module) => ({ default: module.ProfileDialog })));
const ReportDialog = lazy(() => import('./social/ReportDialog').then((module) => ({ default: module.ReportDialog })));

// settings load the first time they open, then stay mounted so the dialog can animate out
const SettingsDialog = lazy(() => import('./screens/SettingsDialog').then((module) => ({ default: module.SettingsDialog })));

// the inbox (ghost deck results) loads after the shell, with its messages
const InboxButton = lazy(() => import('./solo/InboxButton').then((module) => ({ default: module.InboxButton })));

const FeedbackDialog = lazy(() => import('./screens/FeedbackDialog').then((module) => ({ default: module.FeedbackDialog })));

// "What's new" loads only when there is something to show: once, after an update
const WhatsNewDialog = lazy(() => import('./WhatsNewDialog').then((module) => ({ default: module.WhatsNewDialog })));

// progression (B276, B282): the header and the one-time welcome load after the shell, on servers with Career
const ProgressChip = lazy(() => import('./career/ProgressChip'));
const WelcomeDialog = lazy(() => import('./career/WelcomeDialog'));

// the thank-you after a payment reached the account; servers with accounts only
const SupportNotice = lazy(() => import('./support/SupportNotice').then((module) => ({ default: module.SupportNotice })));

/** Planned maintenance, from the server info: when it starts, and what it means for new tables. */
export function MaintenanceChip() {
  const info = useServerInfo();
  const at = info.data?.maintenanceAt ?? 0;
  if (!at) return null;
  return <MaintenanceBanner key={at} at={at} message={info.data?.maintenanceMessage?.trim()} />;
}

function MaintenanceBanner({ at, message }: { at: number; message?: string }) {
  const t = useT();
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const id = window.setInterval(() => setNow(Date.now()), 30_000);
    return () => clearInterval(id);
  }, []);
  const label = at > now
    ? t('shell.maintenance', { time: new Date(at).toLocaleTimeString(undefined, { hour: 'numeric', minute: '2-digit' }) })
    : t('shell.maintenanceNow');
  return (
    <span className={styles.maintenance} role="status" title={[t('shell.maintenanceHint'), message].filter(Boolean).join(' ')}>
      <Wrench size={16} aria-hidden="true" />
      {label}
    </span>
  );
}

function FeedbackHost() {
  const open = useShellUi((state) => state.feedbackOpen);
  const setOpen = useShellUi((state) => state.setFeedbackOpen);
  const [loaded, setLoaded] = useState(false);
  if (open && !loaded) setLoaded(true);
  return loaded ? <Suspense fallback={null}><FeedbackDialog open={open} onOpenChange={setOpen} /></Suspense> : null;
}

function SettingsHost({ open, onOpenChange }: { open: boolean; onOpenChange(open: boolean): void }) {
  const [loaded, setLoaded] = useState(false);
  if (open && !loaded) setLoaded(true);
  return loaded ? <Suspense fallback={null}><SettingsDialog open={open} onOpenChange={onOpenChange} /></Suspense> : null;
}

/** After an update (the service worker's reload, or any later visit), the new version's notes, once. */
function WhatsNewHost() {
  const [notes, setNotes] = useState<ReleaseNotes | null>(null);
  useEffect(() => {
    let live = true;
    void import('./whatsNew').then(({ pendingReleaseNotes }) => pendingReleaseNotes()).then((pending) => {
      if (live && pending) setNotes(pending);
    });
    return () => {
      live = false;
    };
  }, []);
  return notes ? <Suspense fallback={null}><WhatsNewDialog notes={notes} onClose={() => setNotes(null)} /></Suspense> : null;
}

function SupportHost() {
  const accounts = useServerInfo().data?.accounts === true;
  return accounts ? <Suspense fallback={null}><SupportNotice /></Suspense> : null;
}

function SocialHost() {
  const lobbyOpened = useLobby((state) => state.open || state.profile !== null);
  const [loaded, setLoaded] = useState(false);
  if (lobbyOpened && !loaded) setLoaded(true);
  return loaded ? <Suspense fallback={null}><LobbyDrawer /><ProfileDialog /><ReportDialog /></Suspense> : null;
}

function ImportSheetHost() {
  const opened = useImportSheet((state) => state.session > 0);
  return opened ? <Suspense fallback={null}><ImportSheet /></Suspense> : null;
}

/** The mat every screen outside a match is printed on. */
export function AppShell() {
  const userName = useSession((state) => state.userName);
  const connection = useSession((state) => state.connection);
  const signOut = useSession((state) => state.signOut);
  const avatarId = useSettings((state) => state.settings.avatarId);
  const navigate = useNavigate();
  const settingsOpen = useShellUi((state) => state.settingsOpen);
  const setSettingsOpen = useShellUi((state) => state.setSettingsOpen);
  // Career is a game mode: its screens fill the mat under their own header, below the rail (B275)
  const immersive = useMatch('/career/*') !== null;
  const serverInfo = useServerInfo().data;
  const career = serverInfo?.career === true;
  const t = useT();
  // staff get Admin in the main navbar and account menu; the role is checked again on every admin action
  const staff = useQuery({ queryKey: ['staffMe', userName], queryFn: () => api.staffMe(), enabled: connection === 'open', staleTime: 5 * 60_000 });
  const isStaff = Boolean(staff.data?.role);
  const navFeedback = useQuery({
    queryKey: ['admin', 'navFeedback'],
    queryFn: () => api.adminFeedback('new'),
    enabled: connection === 'open' && isStaff,
    staleTime: 30_000,
    refetchInterval: 60_000,
  });
  const navReports = useQuery({
    queryKey: ['admin', 'navReports'],
    queryFn: () => api.adminGetReports(true),
    enabled: connection === 'open' && isStaff,
    staleTime: 30_000,
    refetchInterval: 60_000,
  });
  const openAdminCount = (navFeedback.data?.length ?? 0) + (navReports.data?.length ?? 0);
  const openAdminLabel = openAdminCount > 99 ? '99+' : String(openAdminCount);
  const support = serverInfo?.support === true;

  return (
    <div className={[styles.mat, immersive ? styles.immersive : ''].join(' ')}>
      <Stitch />
      {(
        <header className={styles.rail}>
          <NavLink to="/" className={styles.brand} aria-label={t('shell.home', { app: APP_NAME })}>
            <Mark />
            <span>{APP_NAME}</span>
          </NavLink>
          <nav className={styles.nav} aria-label={t('shell.nav')}>
            {NAV.filter((item) => (career || item.to !== '/career') && (career || support || item.to !== '/collection')).map((item) => (
              <NavLink
                key={item.to}
                to={item.to}
                end={item.end}
                className={({ isActive }) => [styles.navItem, isActive ? styles.active : ''].join(' ')}
              >
                {t(item.label)}
              </NavLink>
            ))}
            {isStaff && (
              <NavLink
                to="/admin#feedback"
                className={({ isActive }) => [styles.navItem, styles.navAdmin, isActive ? styles.active : ''].join(' ')}
                title={openAdminCount > 0 ? t('shell.admin.openCount', { count: openAdminCount }) : t('shell.admin')}
              >
                {t('shell.admin')}
                {openAdminCount > 0 && (
                  <span className={styles.navBadge} aria-label={t('shell.admin.openCount', { count: openAdminCount })}>
                    {openAdminLabel}
                  </span>
                )}
              </NavLink>
            )}
          </nav>
          <div className={styles.tools}>
            {connection !== 'open' && (
              <span className={styles.offline} role="status">
                <WifiOff size={16} aria-hidden="true" />
                {connection === 'reconnecting' ? t('shell.reconnecting') : t('shell.offline')}
              </span>
            )}
            <MaintenanceChip />
            {career && connection === 'open' && <Suspense fallback={null}><ProgressChip /></Suspense>}
            {connection === 'open' && <Suspense fallback={null}><InboxButton /></Suspense>}
            <LobbyButton />
            <span className={styles.secondaryTool}>
              <IconButton label={t('shell.updates')} icon={<Megaphone size={18} />} onClick={() => navigate('/updates')} />
            </span>
            <a
              className={[styles.toolLink, styles.secondaryTool].join(' ')}
              href={DISCORD_URL}
              target="_blank"
              rel="noreferrer"
              aria-label={t('shell.discord')}
              title={t('shell.discord')}
            >
              <DiscordMark size={18} />
            </a>
            <span className={styles.secondaryTool}>
              <IconButton label={t('shell.guide')} icon={<BookOpen size={18} />} onClick={() => navigate('/guide')} />
            </span>
            <span className={styles.tertiaryTool}>
              <IconButton label={t('shell.settings')} icon={<Settings size={18} />} onClick={() => setSettingsOpen(true)} />
            </span>
            <DropdownMenu.Root>
              <DropdownMenu.Trigger className={styles.user} aria-label={t('shell.account', { name: userName })}>
                <Avatar name={userName} avatarId={avatarId} size="sm" />
                <span>{userName}</span>
              </DropdownMenu.Trigger>
              <DropdownMenu.Portal>
                <DropdownMenu.Content className={styles.menu} align="end" sideOffset={8}>
                  <DropdownMenu.Item className={styles.menuItem} onSelect={() => useLobby.getState().openProfile(userName)}>
                    <IdCard size={16} aria-hidden="true" /> {t('shell.profile')}
                  </DropdownMenu.Item>
                  <DropdownMenu.Item className={styles.menuItem} onSelect={() => setSettingsOpen(true)}>
                    <Settings size={16} aria-hidden="true" /> {t('shell.settings')}
                  </DropdownMenu.Item>
                  {isStaff && (
                    <DropdownMenu.Item className={styles.menuItem} onSelect={() => navigate('/admin#feedback')}>
                      <ShieldCheck size={16} aria-hidden="true" />
                      <span>{t('shell.admin')}</span>
                      {openAdminCount > 0 && <span className={styles.menuBadge}>{openAdminLabel}</span>}
                    </DropdownMenu.Item>
                  )}
                  <DropdownMenu.Item className={styles.menuItem} onSelect={() => useShellUi.getState().setFeedbackOpen(true)}>
                    <MessageSquare size={16} aria-hidden="true" /> {t('shell.feedback')}
                  </DropdownMenu.Item>
                  {support && (
                    <DropdownMenu.Item className={styles.menuItem} onSelect={() => navigate('/support')}>
                      <Heart size={16} aria-hidden="true" /> {t('shell.support')}
                    </DropdownMenu.Item>
                  )}
                  <DropdownMenu.Item className={styles.menuItem} onSelect={() => navigate('/updates')}>
                    <Megaphone size={16} aria-hidden="true" /> {t('shell.updates')}
                  </DropdownMenu.Item>
                  <DropdownMenu.Item className={styles.menuItem} onSelect={() => window.open(DISCORD_URL, '_blank', 'noopener,noreferrer')}>
                    <DiscordMark size={16} /> {t('shell.discord')}
                  </DropdownMenu.Item>
                  <DropdownMenu.Item className={styles.menuItem} onSelect={() => navigate('/guide')}>
                    <BookOpen size={16} aria-hidden="true" /> {t('shell.guide')}
                  </DropdownMenu.Item>
                  <DropdownMenu.Item className={styles.menuItem} onSelect={() => navigate('/about')}>
                    <Info size={16} aria-hidden="true" /> {t('shell.about')}
                  </DropdownMenu.Item>
                  <DropdownMenu.Separator className={styles.menuRule} />
                  <DropdownMenu.Item className={styles.menuItem} onSelect={() => void signOut(false)}>
                    <LogOut size={16} aria-hidden="true" /> {t('shell.signOut')}
                  </DropdownMenu.Item>
                  <DropdownMenu.Separator className={styles.menuRule} />
                  <div className={styles.menuFoot}>
                    <CommitStamp compact serverCommit={serverInfo?.commit} serverVersion={serverInfo?.version} />
                  </div>
                </DropdownMenu.Content>
              </DropdownMenu.Portal>
            </DropdownMenu.Root>
          </div>
        </header>
      )}
      <main className={styles.main}>
        <TableLightScope>
          <Outlet />
        </TableLightScope>
      </main>
      {!immersive && (
        <footer className={styles.buildFoot} aria-label="Build information">
          <CommitStamp compact serverCommit={serverInfo?.commit} serverVersion={serverInfo?.version} />
        </footer>
      )}
      <SocialHost />
      <TableJoinWatch />
      <SettingsHost open={settingsOpen} onOpenChange={setSettingsOpen} />
      <FeedbackHost />
      <WhatsNewHost />
      <SupportHost />
      {career && connection === 'open' && <Suspense fallback={null}><WelcomeDialog /></Suspense>}
      <ImportSheetHost />
      <Toaster />
    </div>
  );
}
