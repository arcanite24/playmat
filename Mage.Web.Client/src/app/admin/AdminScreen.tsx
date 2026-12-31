import * as Tabs from '@radix-ui/react-tabs';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import {
  Activity,
  AlertTriangle,
  ArrowLeft,
  Ban,
  Cpu,
  Database,
  Eye,
  FileClock,
  Flag,
  Gamepad2,
  Heart,
  Image,
  KeyRound,
  Lock,
  LogOut,
  Megaphone,
  MessageSquareWarning,
  Mic,
  MicOff,
  Power,
  RefreshCw,
  Settings,
  Shield,
  Table2,
  Trash2,
  UserCheck,
  Users,
  type LucideIcon,
} from 'lucide-react';
import { useEffect, useState, type FormEvent, type ReactNode } from 'react';
import { Link, useLocation, useNavigate } from 'react-router-dom';
import { createApi } from '../../protocol/generated/api';
import type { ClientErrorGroup, PlayerReport, ServerStats, TableView, UserView } from '../../protocol/generated/views';
import { RpcClient } from '../../core/rpc/RpcClient';
import { APP_NAME } from '../brand';
import { api as appApi } from '../connection';
import { useSession } from '../stores/session';
import { Button } from '../ui/Button';
import { Field } from '../ui/Field';
import { Mark } from '../ui/Mark';
import { AccessPage } from './AccessPage';
import { AccountsPage } from './AccountsPage';
import { AuditPage } from './AuditPage';
import { ConfirmAction } from './ConfirmAction';
import { FeedbackPage } from './FeedbackPage';
import { ImagesPage } from './ImagesPage';
import { SettingsPage } from './SettingsPage';
import { SoloPage } from './SoloPage';
import { StaffPage } from './StaffPage';
import { SupportPage } from './SupportPage';
import { SelfPlayPage } from './SelfPlayPage';
import { SwarmPage } from './SwarmPage';
import { UpdatesPage } from './UpdatesPage';
import { atLeast, describeAge, formatBytes, formatDate, formatDuration, MUTE_CHOICES, type StaffRole } from './adminFormat';
import styles from './AdminScreen.module.css';

export type AdminApi = ReturnType<typeof createApi>;

interface StaffSession {
  api: AdminApi;
  role: StaffRole;
  /** the name the audit log records */
  actor: string;
}

interface SectionDef {
  id: string;
  label: string;
  description: string;
  role: StaffRole;
  icon: LucideIcon;
}

interface SectionGroup {
  label: string;
  items: SectionDef[];
}

const SECTION_GROUPS: SectionGroup[] = [
  {
    label: 'Inbox',
    items: [
      { id: 'overview', label: 'Overview', description: 'Live server health, traffic, memory, and engine diagnostics.', role: 'moderator', icon: Activity },
      { id: 'feedback', label: 'Feedback & bugs', description: 'In-game bug reports, feature ideas, and notes sent by players.', role: 'moderator', icon: MessageSquareWarning },
      { id: 'reports', label: 'Player reports', description: 'Conduct reports submitted against players during or after matches.', role: 'moderator', icon: Flag },
      { id: 'errors', label: 'Client errors', description: 'Grouped browser crashes and unhandled exceptions reported by the web client.', role: 'moderator', icon: AlertTriangle },
    ],
  },
  {
    label: 'Live',
    items: [
      { id: 'players', label: 'Online players', description: 'Connected sessions with quick mute, lock, deactivate, and disconnect controls.', role: 'moderator', icon: Users },
      { id: 'accounts', label: 'Accounts', description: 'Search registered accounts, email status, locks, and progression.', role: 'moderator', icon: UserCheck },
      { id: 'tables', label: 'Tables', description: 'Open rooms and active games with spectator and removal actions.', role: 'moderator', icon: Table2 },
    ],
  },
  {
    label: 'Server',
    items: [
      { id: 'broadcast', label: 'Broadcast', description: 'Send a live announcement to every connected player.', role: 'admin', icon: Megaphone },
      { id: 'access', label: 'Access', description: 'Manage allowlist entries, invite links, and pending access requests.', role: 'admin', icon: Lock },
      { id: 'settings', label: 'Settings', description: 'Runtime flags, maintenance schedule, and server configuration.', role: 'admin', icon: Settings },
      { id: 'solo', label: 'Single player', description: 'Tune Career, solo games, and AI opponent behavior.', role: 'admin', icon: Gamepad2 },
      { id: 'support', label: 'Support', description: 'Server costs, supporter contributions, and payment ledger.', role: 'admin', icon: Heart },
      { id: 'updates', label: 'Updates', description: 'Check for new releases and monitor in-place server updates.', role: 'admin', icon: RefreshCw },
    ],
  },
  {
    label: 'Platform',
    items: [
      { id: 'selfplay', label: 'Self-play', description: 'Self-play match volume, throughput, and stop rates.', role: 'admin', icon: Cpu },
      { id: 'images', label: 'Images', description: 'Card art cache status and warm-up diagnostics.', role: 'admin', icon: Image },
      { id: 'swarm', label: 'Swarm', description: 'Distributed Mana@Home worker activity and contributions.', role: 'admin', icon: Database },
      { id: 'staff', label: 'Staff', description: 'Grant or revoke moderator, admin, and owner roles.', role: 'owner', icon: Shield },
      { id: 'audit', label: 'Audit log', description: 'Chronological record of every staff action and reason.', role: 'moderator', icon: FileClock },
    ],
  },
];

const ALL_SECTIONS: SectionDef[] = SECTION_GROUPS.flatMap((g) => g.items);

/**
 * The server's admin console. Staff open it on their own signed-in session (Admin in the main navbar or account menu)
 * and see the sections their role allows. The shared admin password is a break-glass key: Console sign-in opens a
 * connection of its own as an owner, for when nobody with a role can sign in.
 */
export function AdminScreen() {
  const phase = useSession((state) => state.phase);
  const userName = useSession((state) => state.userName);
  const client = useQueryClient();
  const [console_, setConsole] = useState<{ api: AdminApi; rpc: RpcClient } | null>(null);
  const [dropped, setDropped] = useState(false);
  useEffect(() => () => console_?.rpc.disconnect(), [console_]);
  // opened from a bookmark: come back on this device's remembered sign-in
  useEffect(() => {
    if (useSession.getState().phase === 'signedOut') void useSession.getState().resume();
  }, []);
  const me = useQuery({
    queryKey: ['staffMe', userName],
    queryFn: () => appApi.staffMe(),
    enabled: phase === 'signedIn',
    staleTime: 60_000,
  });

  function endConsole() {
    setConsole(null);
    client.removeQueries({ queryKey: ['admin'] });
    void client.invalidateQueries({ queryKey: ['staffMe'] });
  }

  const staff: StaffSession | null = console_
    ? { api: console_.api, role: 'owner', actor: 'console' }
    : phase === 'signedIn' && me.data?.role ? { api: appApi, role: me.data.role as StaffRole, actor: me.data.actor ?? userName } : null;

  if (!staff) {
    return (
      <main className={styles.page}>
        <header className={styles.head}>
          <div className={styles.headInner}>
            <div className={styles.headLeft}>
              <Link to="/" className={styles.back}><ArrowLeft size={15} aria-hidden="true" /> {APP_NAME}</Link>
              <span className={styles.brandMark}>
                <Mark />
                <h1 className={styles.title}>Server admin</h1>
              </span>
            </div>
          </div>
        </header>
        <div className={styles.signInWrap}>
          <div className={styles.signIn}>
            <h2 className={styles.signInHeading}>Staff access required</h2>
            {phase === 'signingIn' || me.isLoading ? <p className={styles.quiet}>Checking your role…</p>
              : phase !== 'signedIn' ? <p className={styles.lede}>Sign in with your staff account to open the console. <Link to="/login" state={{ from: '/admin#feedback' }}>Sign in</Link></p>
                : <p className={styles.lede}>{userName} has no staff role on this server. The owner grants roles under Admin, Staff.</p>}
            {me.error && <p className={styles.error}>{String(me.error)}</p>}
            {dropped && <p className={styles.error} role="alert">The console connection dropped. Sign in again.</p>}
            <ConsoleSignIn onSignedIn={(next) => {
              setDropped(false);
              next.rpc.onSessionStart(() => {
                setDropped(true);
                endConsole();
              });
              setConsole(next);
            }} />
          </div>
        </div>
      </main>
    );
  }

  return <Console key={staff.actor} staff={staff} isBreakGlass={Boolean(console_)} onLeaveConsole={endConsole} />;
}

function ConsoleSignIn({ onSignedIn }: { onSignedIn(admin: { api: AdminApi; rpc: RpcClient }): void }) {
  const serverUrl = useSession((state) => state.serverUrl);
  const [password, setPassword] = useState('');
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  async function submit(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    setError(null);
    const rpc = new RpcClient();
    const api = createApi(rpc);
    try {
      await rpc.connect(serverUrl);
      const ok = await api.connectAdmin(password);
      if (!ok) throw new Error('The server refused the admin password.');
      setPassword('');
      onSignedIn({ api, rpc });
    } catch (caught) {
      rpc.disconnect();
      setError(caught instanceof Error ? caught.message : String(caught));
    } finally {
      setBusy(false);
    }
  }

  return (
    <details className={styles.breakGlass}>
      <summary><KeyRound size={15} aria-hidden="true" /> Console sign-in</summary>
      <form className={styles.signIn} onSubmit={submit}>
        <p className={styles.quiet}>For when no owner can sign in: the server's admin password (XMAGE_ADMIN_PASSWORD) opens the console as an owner on its own connection. Wrong passwords slow further tries down.</p>
        <Field label="Admin password" type="password" value={password} autoComplete="current-password"
          onChange={(event) => setPassword(event.target.value)} required />
        {error && <p className={styles.error} role="alert">{error}</p>}
        <Button type="submit" variant="decision" busy={busy} disabled={!password}>Open the console</Button>
      </form>
    </details>
  );
}

function Console({ staff, isBreakGlass, onLeaveConsole }: {
  staff: StaffSession;
  isBreakGlass: boolean;
  onLeaveConsole: () => void;
}) {
  const { api, role } = staff;
  const location = useLocation();
  const navigate = useNavigate();
  const allowedGroups = SECTION_GROUPS
    .map((group) => ({ ...group, items: group.items.filter((section) => atLeast(role, section.role)) }))
    .filter((group) => group.items.length > 0);
  const allowedIds = new Set(allowedGroups.flatMap((g) => g.items.map((s) => s.id)));

  const hashId = (location.hash || window.location.hash).slice(1);
  const section = allowedIds.has(hashId) ? hashId : 'overview';

  function choose(next: string) {
    navigate({ hash: `#${next}` }, { replace: true });
  }

  // Live inbox counts for the sidebar pills and sticky header quick-jump chips
  const feedbackNew = useQuery({
    queryKey: ['admin', 'feedback', 'new'],
    queryFn: () => api.adminFeedback('new'),
    refetchInterval: 30_000,
  });
  const reportsOpen = useQuery({
    queryKey: ['admin', 'reports', true],
    queryFn: () => api.adminGetReports(true),
    refetchInterval: 30_000,
  });
  const errorsOpen = useQuery({
    queryKey: ['admin', 'errors', false],
    queryFn: () => api.adminClientErrors(false),
    refetchInterval: 30_000,
  });

  const counts: Record<string, number> = {
    feedback: feedbackNew.data?.length ?? 0,
    reports: reportsOpen.data?.length ?? 0,
    errors: errorsOpen.data?.length ?? 0,
  };

  const activeDef = ALL_SECTIONS.find((s) => s.id === section) ?? ALL_SECTIONS[0];

  return (
    <main className={styles.page}>
      <header className={styles.head}>
        <div className={styles.headInner}>
          <div className={styles.headLeft}>
            <Link to="/" className={styles.back}><ArrowLeft size={15} aria-hidden="true" /> {APP_NAME}</Link>
            <span className={styles.brandMark}>
              <Mark />
              <h1 className={styles.title}>Server admin</h1>
            </span>
          </div>
          <div className={styles.headRight}>
            <div className={styles.quickJumpRow} aria-label="Open inbox counts">
              <button
                type="button"
                className={[styles.quickJump, counts.feedback > 0 ? styles.quickJumpAlert : ''].join(' ')}
                onClick={() => choose('feedback')}
              >
                <MessageSquareWarning size={13} aria-hidden="true" />
                <span>Bugs</span>
                <span className={styles.quickCount}>{counts.feedback}</span>
              </button>
              <button
                type="button"
                className={[styles.quickJump, counts.reports > 0 ? styles.quickJumpAlert : ''].join(' ')}
                onClick={() => choose('reports')}
              >
                <Flag size={13} aria-hidden="true" />
                <span>Reports</span>
                <span className={styles.quickCount}>{counts.reports}</span>
              </button>
              <button
                type="button"
                className={styles.quickJump}
                onClick={() => choose('errors')}
              >
                <AlertTriangle size={13} aria-hidden="true" />
                <span>Errors</span>
                <span className={styles.quickCount}>{counts.errors}</span>
              </button>
            </div>
            <span className={styles.who}>
              <span className={styles.roleDot} aria-hidden="true" />
              {staff.actor} · {staff.role}
            </span>
            {isBreakGlass && (
              <Button size="sm" variant="quiet" icon={<LogOut size={15} />} onClick={onLeaveConsole}>Leave console</Button>
            )}
          </div>
        </div>
      </header>

      <Tabs.Root value={section} onValueChange={choose} orientation="vertical" className={styles.console}>
        <Tabs.List className={styles.sideNav} aria-label="Admin sections">
          {allowedGroups.map((group) => (
            <div key={group.label} className={styles.navGroup} role="group" aria-label={group.label}>
              <span className={styles.navGroupLabel} aria-hidden="true">{group.label}</span>
              {group.items.map((item) => {
                const Icon = item.icon;
                const badge = counts[item.id] ?? 0;
                return (
                  <Tabs.Trigger key={item.id} value={item.id} className={styles.navItem}>
                    <Icon size={15} aria-hidden="true" />
                    <span className={styles.navLabel}>{item.label}</span>
                    {badge > 0 && (
                      <span className={[styles.navBadge, item.id === 'errors' ? styles.navBadgeNeutral : ''].join(' ')}>
                        {badge > 99 ? '99+' : badge}
                      </span>
                    )}
                  </Tabs.Trigger>
                );
              })}
            </div>
          ))}
        </Tabs.List>

        <Tabs.Content value="overview" className={styles.panel}>
          <PanelHeader def={activeDef} />
          <Overview api={api} role={role} onUpdates={() => choose('updates')} />
        </Tabs.Content>
        <Tabs.Content value="players" className={styles.panel}>
          <PanelHeader def={activeDef} />
          <Players api={api} role={role} />
        </Tabs.Content>
        <Tabs.Content value="accounts" className={styles.panel}>
          <PanelHeader def={activeDef} />
          <AccountsPage api={api} role={role} />
        </Tabs.Content>
        <Tabs.Content value="reports" className={styles.panel}>
          <PanelHeader def={activeDef} />
          <Reports api={api} role={role} />
        </Tabs.Content>
        <Tabs.Content value="feedback" className={styles.panel}>
          <PanelHeader def={activeDef} />
          <FeedbackPage api={api} />
        </Tabs.Content>
        <Tabs.Content value="tables" className={styles.panel}>
          <PanelHeader def={activeDef} />
          <TablesPanel api={api} role={role} />
        </Tabs.Content>
        {atLeast(role, 'admin') && (
          <>
            <Tabs.Content value="broadcast" className={styles.panel}>
              <PanelHeader def={activeDef} />
              <Broadcast api={api} />
            </Tabs.Content>
            <Tabs.Content value="access" className={styles.panel}>
              <PanelHeader def={activeDef} />
              <AccessPage api={api} />
            </Tabs.Content>
            <Tabs.Content value="settings" className={styles.panel}>
              <PanelHeader def={activeDef} />
              <SettingsPage api={api} role={role} />
            </Tabs.Content>
            <Tabs.Content value="solo" className={styles.panel}>
              <PanelHeader def={activeDef} />
              <SoloPage api={api} role={role} />
            </Tabs.Content>
            <Tabs.Content value="support" className={styles.panel}>
              <PanelHeader def={activeDef} />
              <SupportPage api={api} />
            </Tabs.Content>
            <Tabs.Content value="updates" className={styles.panel}>
              <PanelHeader def={activeDef} />
              <UpdatesPage api={api} role={role} />
            </Tabs.Content>
            <Tabs.Content value="selfplay" className={styles.panel}>
              <PanelHeader def={activeDef} />
              <SelfPlayPage api={api} />
            </Tabs.Content>
            <Tabs.Content value="images" className={styles.panel}>
              <PanelHeader def={activeDef} />
              <ImagesPage api={api} />
            </Tabs.Content>
            <Tabs.Content value="swarm" className={styles.panel}>
              <PanelHeader def={activeDef} />
              <SwarmPage />
            </Tabs.Content>
          </>
        )}
        {atLeast(role, 'owner') && (
          <Tabs.Content value="staff" className={styles.panel}>
            <PanelHeader def={activeDef} />
            <StaffPage api={api} actor={staff.actor} />
          </Tabs.Content>
        )}
        <Tabs.Content value="errors" className={styles.panel}>
          <PanelHeader def={activeDef} />
          <ClientErrors api={api} />
        </Tabs.Content>
        <Tabs.Content value="audit" className={styles.panel}>
          <PanelHeader def={activeDef} />
          <AuditPage api={api} />
        </Tabs.Content>
      </Tabs.Root>
    </main>
  );
}

function PanelHeader({ def }: { def: SectionDef }) {
  return (
    <header className={styles.panelHead}>
      <h2 className={styles.panelTitle}>{def.label}</h2>
      <p className={styles.panelDesc}>{def.description}</p>
    </header>
  );
}

function EmptyState({ title, body, action }: { title: string; body: string; action?: ReactNode }) {
  return (
    <div className={styles.emptyState}>
      <strong>{title}</strong>
      <p>{body}</p>
      {action}
    </div>
  );
}

function Overview({ api, role, onUpdates }: { api: AdminApi; role: StaffRole; onUpdates: () => void }) {
  const stats = useQuery({ queryKey: ['admin', 'stats'], queryFn: () => api.adminServerStats(), refetchInterval: 5_000 });
  const update = useQuery({
    queryKey: ['admin', 'update'],
    queryFn: () => api.adminUpdateStatus(false),
    enabled: atLeast(role, 'admin'),
    staleTime: 5 * 60_000,
  });
  const data: ServerStats | undefined = stats.data;
  if (stats.error) return <p className={styles.error}>{String(stats.error)}</p>;
  if (!data) return <p className={styles.quiet}>Loading server stats…</p>;
  const bridge = data.bridge;
  const buckets = bridge?.buckets ?? [];
  const limits = bridge?.bucketLimits ?? [];
  const most = Math.max(1, ...buckets);
  const backup = data.backup;
  const maintenance = data.maintenance;
  const disk = data.disk;
  return (
    <div className={styles.overview}>
      <div className={styles.metaBar}>
        <span>Version <strong className={styles.mono}>{data.version ?? 'unknown'}</strong></span>
        {data.commit ? (
          <span>
            commit{' '}
            <a className={styles.code} href={`https://github.com/arcanite24/playmat/commit/${data.commit}`} target="_blank" rel="noreferrer">
              {data.commit.slice(0, 7)}
            </a>
          </span>
        ) : (
          <span>development build</span>
        )}
        {update.data?.updateAvailable && (
          <button type="button" className={styles.linkButton} onClick={onUpdates}>Update available</button>
        )}
        {backup && (
          <span className={backup.problem ? styles.backupBad : undefined}>
            {backup.problem ?? `Last backup ${describeAge((backup.lastOkAt ?? 0) * 1000, data.now ?? 0)}${backup.size ? ` (${backup.size})` : ''}`}
          </span>
        )}
      </div>
      {maintenance && (
        <div className={styles.maintenance}>
          <p>
            Maintenance {(maintenance.startsAt ?? 0) > (data.now ?? 0) ? `at ${formatDate(maintenance.startsAt ?? 0)}` : 'under way'}, announced by {maintenance.by}: no new tables can start.
          </p>
        </div>
      )}
      {disk?.problem && (
        <div className={styles.maintenance}>
          <p className={styles.backupBad}>
            {disk.problem}. Old backups and deploy snapshots are the usual suspects.
          </p>
        </div>
      )}
      <dl className={styles.numbers}>
        <Stat label="Players online" value={data.usersOnline ?? 0} />
        <Stat label="Tables" value={data.tables ?? 0} />
        <Stat label="Games running" value={data.activeGames ?? 0} />
        <Stat label="Connections" value={bridge?.connections ?? 0} />
        <Stat label="CPU (server)" value={data.processCpu !== undefined && data.processCpu >= 0 ? `${Math.round(data.processCpu * 100)}%` : 'n/a'} />
        <Stat label="Load (1 min)" value={data.systemLoad !== undefined && data.systemLoad >= 0 ? `${data.systemLoad.toFixed(2)} / ${data.processors} cores` : 'n/a'} />
        <Stat label="Disk free" value={disk?.total ? `${((disk.free ?? 0) / 2 ** 30).toFixed(1)} / ${Math.round(disk.total / 2 ** 30)} GB` : 'n/a'} />
        <Stat label="Memory" value={`${formatBytes(data.heapUsed ?? 0)} / ${formatBytes(data.heapMax ?? 0)}`} />
        <Stat label="Uptime" value={formatDuration(data.uptimeMillis ?? 0)} />
      </dl>

      <section aria-labelledby="sizes" className={styles.block}>
        <h2 id="sizes">Messages to web clients</h2>
        <p className={styles.quiet}>{(bridge?.messages ?? 0).toLocaleString()} sent, {formatBytes(bridge?.chars ?? 0)} of JSON; {(bridge?.requests ?? 0).toLocaleString()} requests received.</p>
        {(bridge?.stateFullChars ?? 0) > 0 && (
          <p className={styles.quiet}>
            Game states: {(bridge?.statePatches ?? 0).toLocaleString()} sent as patches, {(bridge?.stateComplete ?? 0).toLocaleString()} complete
            ({(bridge?.stateResyncs ?? 0).toLocaleString()} resyncs); {formatBytes(bridge?.stateChars ?? 0)} instead
            of {formatBytes(bridge?.stateFullChars ?? 0)}, {Math.round((1 - (bridge?.stateChars ?? 0) / (bridge?.stateFullChars ?? 1)) * 100)}% saved.
          </p>
        )}
        <ol className={styles.histogram}>
          {buckets.map((count, index) => (
            <li key={index}>
              <span className={styles.bucketLabel}>{index < limits.length ? `<= ${formatBytes(limits[index])}` : `> ${formatBytes(limits[limits.length - 1] ?? 0)}`}</span>
              <span className={styles.bar} style={{ inlineSize: `${(count / most) * 100}%` }} />
              <span className={styles.bucketCount}>{count.toLocaleString()}</span>
            </li>
          ))}
        </ol>
      </section>

      {(data.rustAi?.started ?? 0) > 0 && (
        <section aria-labelledby="rust-ai" className={styles.card}>
          <h2 id="rust-ai">Rust AI</h2>
          <p className={styles.quiet}>
            {(data.rustAi?.started ?? 0).toLocaleString()} games started, {(data.rustAi?.finished ?? 0).toLocaleString()} finished,{' '}
            {(data.rustAi?.stopped ?? 0).toLocaleString()} handed back; {(data.rustAi?.answered ?? 0).toLocaleString()} answers.
          </p>
          {(data.rustAi?.viewsCompared ?? 0) > 0 && (
            <p className={styles.quiet}>
              Views: {(data.rustAi?.viewsCompared ?? 0).toLocaleString()} compared,{' '}
              <span className={(data.rustAi?.viewsDiffering ?? 0) > 0 ? styles.alarm : undefined}>
                {(data.rustAi?.viewsDiffering ?? 0).toLocaleString()} differ
              </span>.
            </p>
          )}
          {(data.rustAi?.promptsCompared ?? 0) > 0 && (
            <p className={styles.quiet}>
              Prompts: {(data.rustAi?.promptsCompared ?? 0).toLocaleString()} compared,{' '}
              <span className={(data.rustAi?.promptsDiffering ?? 0) > 0 ? styles.alarm : undefined}>
                {(data.rustAi?.promptsDiffering ?? 0).toLocaleString()} differ
              </span>; game log: {(data.rustAi?.logLinesCompared ?? 0).toLocaleString()} lines compared,{' '}
              <span className={(data.rustAi?.logLinesDiffering ?? 0) > 0 ? styles.alarm : undefined}>
                {(data.rustAi?.logLinesDiffering ?? 0).toLocaleString()} differ
              </span>.
            </p>
          )}
        </section>
      )}

      <section aria-labelledby="heavy" className={styles.block}>
        <h2 id="heavy">Heaviest callbacks</h2>
        <div className={styles.tableWrap} tabIndex={0} role="region" aria-labelledby="heavy">
          <table className={styles.table}>
            <thead><tr><th>Callback</th><th>Sent</th><th>Total</th><th>Largest</th></tr></thead>
            <tbody>
              {(bridge?.heaviest ?? []).map((entry) => (
                <tr key={entry.method}>
                  <td className={styles.mono}>{entry.method}</td>
                  <td>{(entry.count ?? 0).toLocaleString()}</td>
                  <td>{formatBytes(entry.chars ?? 0)}</td>
                  <td className={(entry.maxChars ?? 0) > 256 * 1024 ? styles.alarm : undefined}>{formatBytes(entry.maxChars ?? 0)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </section>

      {(bridge?.large?.length ?? 0) > 0 && (
        <section aria-labelledby="large" className={styles.card}>
          <h2 id="large" className={styles.alarm}>Messages over 256 KB</h2>
          <ul className={styles.list}>
            {bridge!.large!.map((entry, index) => (
              <li key={index} className={styles.mono}>
                {entry.method} · {formatBytes(entry.chars ?? 0)} · {describeAge(entry.at ?? 0, data.now ?? 0)}{entry.objectId ? ` · ${entry.objectId}` : ''}
              </li>
            ))}
          </ul>
        </section>
      )}
    </div>
  );
}

function Stat({ label, value }: { label: string; value: string | number }) {
  return (
    <div className={styles.stat}>
      <dt>{label}</dt>
      <dd>{value}</dd>
    </div>
  );
}

type PlayerAction = { kind: 'lock' | 'deactivate' | 'disconnect'; name: string; sessionId?: string };

function Players({ api, role }: { api: AdminApi; role: StaffRole }) {
  const client = useQueryClient();
  const users = useQuery({ queryKey: ['admin', 'users'], queryFn: () => api.adminGetUsers(), refetchInterval: 5_000 });
  const [filter, setFilter] = useState('');
  const [minutes, setMinutes] = useState(MUTE_CHOICES[1].minutes);
  const [pending, setPending] = useState<PlayerAction | null>(null);
  const admin = atLeast(role, 'admin');
  const act = useMutation({
    mutationFn: (work: () => Promise<unknown>) => work(),
    onSettled: () => client.invalidateQueries({ queryKey: ['admin', 'users'] }),
  });
  const list = (users.data ?? []).filter((user: UserView) => !filter || user.userName?.toLowerCase().includes(filter.toLowerCase()));
  const now = users.dataUpdatedAt;
  const choice = MUTE_CHOICES.find((c) => c.minutes === minutes)?.label ?? `${minutes} minutes`;

  async function confirm(reason: string) {
    if (!pending) return;
    if (pending.kind === 'lock') await api.adminLockUser(pending.name, minutes, reason);
    else if (pending.kind === 'deactivate') await api.adminActivateUser(pending.name, false, reason);
    else await api.adminDisconnectUser(pending.sessionId!, reason);
    setPending(null);
    await client.invalidateQueries({ queryKey: ['admin', 'users'] });
  }

  return (
    <div className={styles.block}>
      <div className={styles.toolbarBar}>
        <div className={styles.toolbar}>
          <Field label="Find a player" value={filter} onChange={(event) => setFilter(event.target.value)} placeholder="Search by name" />
          <label className={styles.select}>
            <span>{admin ? 'Mute or lock for' : 'Mute for'}</span>
            <select value={minutes} onChange={(event) => setMinutes(Number(event.target.value))}>
              {MUTE_CHOICES.map((c) => <option key={c.minutes} value={c.minutes}>{c.label}</option>)}
            </select>
          </label>
        </div>
        <span className={styles.quiet}>{list.length} shown</span>
      </div>
      {pending && (
        <ConfirmAction
          title={pending.kind === 'lock' ? `Lock ${pending.name} out` : pending.kind === 'deactivate' ? `Deactivate ${pending.name}` : `Sign ${pending.name} out`}
          what={pending.kind === 'lock' ? `${pending.name} is signed out and can't sign in for ${choice}.`
            : pending.kind === 'deactivate' ? `${pending.name} is signed out and can't sign in until the account is activated again.`
              : `${pending.name} is signed out now and can sign in again straight away.`}
          confirmLabel={pending.kind === 'lock' ? 'Lock out' : pending.kind === 'deactivate' ? 'Deactivate' : 'Sign out'}
          onConfirm={confirm}
          onCancel={() => setPending(null)}
        />
      )}
      {act.error && <p className={styles.error}>{String(act.error)}</p>}
      {list.length === 0 ? (
        <EmptyState title="No matching players" body={filter ? 'No online player matches that filter.' : 'Nobody is connected right now.'} />
      ) : (
        <div className={styles.tableWrap} tabIndex={0} role="region" aria-label="Online players">
          <table className={styles.table}>
            <thead><tr><th>Player</th><th>Address</th><th>Status</th><th>Playing</th><th>Online for</th><th><span className="visually-hidden">Actions</span></th></tr></thead>
            <tbody>
              {list.map((user, index) => {
                const name = user.userName ?? '';
                const muted = !!user.muteChatUntil && user.muteChatUntil > now;
                return (
                  <tr key={user.sessionId || `${name}-${index}`}>
                    <td><strong>{name}</strong>{muted && <span className={[styles.chip, styles.chipOff].join(' ')}>muted</span>}</td>
                    <td className={styles.mono}>{user.host}</td>
                    <td>{user.userState}</td>
                    <td className={styles.clip}>{user.gameInfo}</td>
                    <td>{user.timeConnected ? formatDuration(now - user.timeConnected) : ''}</td>
                    <td className={styles.actions}>
                      {muted
                        ? <Button size="sm" variant="quiet" icon={<Mic size={14} />} title={`Let ${name} chat again`}
                          onClick={() => act.mutate(() => api.adminMuteUser(name, 0))}>Unmute</Button>
                        : <Button size="sm" variant="quiet" icon={<MicOff size={14} />} title={`Mute ${name} for ${choice}`}
                          onClick={() => act.mutate(() => api.adminMuteUser(name, minutes))}>Mute</Button>}
                      {admin && (
                        <>
                          <Button size="sm" variant="quiet" icon={<Ban size={14} />} title={`Lock ${name} out for ${choice}`}
                            onClick={() => setPending({ kind: 'lock', name })}>Lock</Button>
                          <Button size="sm" variant="quiet" icon={<Power size={14} />} title={`Deactivate ${name}'s account`}
                            onClick={() => setPending({ kind: 'deactivate', name })}>Deactivate</Button>
                        </>
                      )}
                      <Button size="sm" variant="danger" icon={<LogOut size={14} />} title={`Sign ${name} out`} disabled={!user.sessionId}
                        onClick={() => setPending({ kind: 'disconnect', name, sessionId: user.sessionId })}>Sign out</Button>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}
      <p className={styles.quiet}>Offline players are managed under Accounts.</p>
    </div>
  );
}

function TablesPanel({ api, role }: { api: AdminApi; role: StaffRole }) {
  const client = useQueryClient();
  const room = useQuery({ queryKey: ['admin', 'room'], queryFn: () => api.serverGetMainRoomId(), staleTime: Infinity });
  const tables = useQuery({
    queryKey: ['admin', 'tables', room.data],
    queryFn: () => api.roomGetAllTables(room.data!),
    enabled: !!room.data,
    refetchInterval: 5_000,
  });
  const [pending, setPending] = useState<TableView | null>(null);
  const [watchError, setWatchError] = useState<string | null>(null);
  const navigate = useNavigate();
  const ownSession = api === appApi;

  async function watch(table: TableView) {
    setWatchError(null);
    try {
      const gameId = await api.adminTableWatch(table.tableId!);
      if (gameId) navigate(`/game/${gameId}`);
      else setWatchError(`"${table.tableName}" has no game running that you can watch.`);
    } catch (caught) {
      setWatchError(caught instanceof Error ? caught.message : String(caught));
    }
  }

  async function remove(reason: string) {
    await api.adminTableRemove(pending!.tableId!, reason);
    setPending(null);
    await client.invalidateQueries({ queryKey: ['admin', 'tables'] });
  }

  return (
    <div className={styles.block}>
      {pending && (
        <ConfirmAction title={`Remove "${pending.tableName}"`} what={`The table closes and its players lose the game: ${pending.seatsInfo || 'no one seated'}.`}
          confirmLabel="Remove" onConfirm={remove} onCancel={() => setPending(null)} />
      )}
      {watchError && <p className={styles.error} role="alert">{watchError}</p>}
      {tables.data?.length === 0 ? (
        <EmptyState title="No open tables" body="Active matches and waiting rooms appear here automatically." />
      ) : (
        <div className={styles.tableWrap} tabIndex={0} role="region" aria-label="Open tables">
          <table className={styles.table}>
            <thead><tr><th>Table</th><th>Host</th><th>Game</th><th>State</th><th>Seats</th><th><span className="visually-hidden">Actions</span></th></tr></thead>
            <tbody>
              {(tables.data ?? []).map((table: TableView) => (
                <tr key={table.tableId}>
                  <td><strong>{table.tableName}</strong></td>
                  <td>{table.controllerName}</td>
                  <td>{table.gameType} · {table.deckType}</td>
                  <td><span className={[styles.chip, table.tableState === 'DUELING' ? styles.chipOn : ''].join(' ')}>{table.tableStateText ?? table.tableState}</span></td>
                  <td className={styles.clip}>{table.seatsInfo}</td>
                  <td className={styles.actions}>
                    {ownSession && table.tableState === 'DUELING' && (
                      <Button size="sm" variant="quiet" icon={<Eye size={14} />} title={`Watch ${table.tableName}, whatever its spectator settings`}
                        onClick={() => watch(table)}>Watch</Button>
                    )}
                    {atLeast(role, 'admin') && (
                      <Button size="sm" variant="danger" icon={<Trash2 size={14} />} onClick={() => setPending(table)}>Remove</Button>
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </div>
  );
}

function Reports({ api, role }: { api: AdminApi; role: StaffRole }) {
  const client = useQueryClient();
  const [openOnly, setOpenOnly] = useState(true);
  const reports = useQuery({ queryKey: ['admin', 'reports', openOnly], queryFn: () => api.adminGetReports(openOnly), refetchInterval: 15_000 });
  const close = useMutation({
    mutationFn: ({ id, resolution }: { id: number; resolution: string }) => api.adminCloseReport(id, resolution),
    onSettled: () => {
      void client.invalidateQueries({ queryKey: ['admin', 'reports'] });
      void client.invalidateQueries({ queryKey: ['admin', 'navReports'] });
    },
  });
  const now = reports.dataUpdatedAt;
  return (
    <div className={styles.block}>
      <div className={styles.toolbarBar}>
        <div className={styles.filterGroup} role="group" aria-label="Filter reports">
          <button type="button" className={styles.filterPill} aria-pressed={openOnly} onClick={() => setOpenOnly(true)}>
            Open
          </button>
          <button type="button" className={styles.filterPill} aria-pressed={!openOnly} onClick={() => setOpenOnly(false)}>
            All reports
          </button>
        </div>
        <span className={styles.quiet}>{(reports.data ?? []).length} shown</span>
      </div>
      {reports.error && <p className={styles.error}>{String(reports.error)}</p>}
      {reports.data?.length === 0 && (
        <EmptyState
          title={openOnly ? 'No open reports' : 'No reports yet'}
          body={openOnly ? 'Player conduct reports awaiting moderation appear here.' : 'No player reports have been recorded on this server.'}
        />
      )}
      <ul className={styles.reports}>
        {(reports.data ?? []).map((report: PlayerReport) => (
          <li key={report.id} className={styles.report}>
            <div className={styles.reportMeta}>
              <span className={[styles.chip, report.open ? styles.chipBug : styles.chipDone].join(' ')}>
                {report.open ? 'Open' : 'Closed'}
              </span>
              <strong>{report.reported}</strong>
              <span>for <strong>{report.reason}</strong></span>
              <span>by {report.reporter}</span>
              <span title={formatDate(report.createdAt ?? 0)}>{describeAge(report.createdAt ?? 0, now)}</span>
              {report.gameId && <span className={styles.contextChip}>Game {report.gameId}</span>}
            </div>
            {report.details && <blockquote>{report.details}</blockquote>}
            {report.open
              ? <CloseReport api={api} role={role} report={report} onClose={(resolution) => close.mutate({ id: report.id!, resolution })} />
              : <p className={styles.quiet}>Closed: {report.resolution || 'no note'}</p>}
          </li>
        ))}
      </ul>
    </div>
  );
}

function CloseReport({ api, role, report, onClose }: { api: AdminApi; role: StaffRole; report: PlayerReport; onClose(resolution: string): void }) {
  const [note, setNote] = useState('');
  const [error, setError] = useState<string | null>(null);
  const name = report.reported ?? '';
  const why = `report ${report.id}: ${report.reason}`;
  async function act(work: () => Promise<unknown>, done: string) {
    setError(null);
    try {
      await work();
      onClose(note.trim() ? `${done}. ${note.trim()}` : done);
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : String(caught));
    }
  }
  return (
    <div className={styles.reportFoot}>
      <div className={styles.reportNoteField}>
        <Field label="Resolution note" value={note} onChange={(event) => setNote(event.target.value)} placeholder="Optional moderation note" />
      </div>
      <div className={styles.inline}>
        <Button size="sm" onClick={() => act(() => api.adminMuteUser(name, 24 * 60, why), 'Muted for a day')}>Mute 1d</Button>
        {atLeast(role, 'admin') && (
          <Button size="sm" variant="danger" onClick={() => act(() => api.adminLockUser(name, 7 * 24 * 60, why), 'Locked out for a week')}>Lock 7d</Button>
        )}
        <Button size="sm" variant="quiet" onClick={() => onClose(note.trim() || 'No action')}>Close</Button>
      </div>
      {error && <span className={styles.error} role="alert">{error}</span>}
    </div>
  );
}

function ClientErrors({ api }: { api: AdminApi }) {
  const client = useQueryClient();
  const [showResolved, setShowResolved] = useState(false);
  const errors = useQuery({ queryKey: ['admin', 'errors', showResolved], queryFn: () => api.adminClientErrors(showResolved), refetchInterval: 15_000 });
  const resolve = useMutation({
    mutationFn: ({ id, resolved }: { id: number; resolved: boolean }) => api.adminClientErrorResolve(id, resolved),
    onSettled: () => client.invalidateQueries({ queryKey: ['admin', 'errors'] }),
  });
  const now = errors.dataUpdatedAt;
  return (
    <div className={styles.block}>
      <div className={styles.toolbarBar}>
        <div className={styles.filterGroup} role="group" aria-label="Filter client errors">
          <button type="button" className={styles.filterPill} aria-pressed={!showResolved} onClick={() => setShowResolved(false)}>
            Open
          </button>
          <button type="button" className={styles.filterPill} aria-pressed={showResolved} onClick={() => setShowResolved(true)}>
            Include resolved
          </button>
        </div>
        <span className={styles.quiet}>{(errors.data ?? []).length} groups</span>
      </div>
      {errors.error && <p className={styles.error}>{String(errors.error)}</p>}
      {resolve.error && <p className={styles.error} role="alert">{resolve.error.message}</p>}
      {errors.data?.length === 0 && (
        <EmptyState
          title={showResolved ? 'No client errors recorded' : 'No open client errors'}
          body="Each kind of browser crash appears once with occurrence count and latest stack trace."
        />
      )}
      <ul className={styles.reports}>
        {(errors.data ?? []).map((error: ClientErrorGroup) => (
          <li key={error.id} className={styles.report}>
            <div className={styles.reportMeta}>
              <span className={[styles.chip, error.resolved ? styles.chipDone : styles.chipBug].join(' ')}>
                {error.count ?? 1}x
              </span>
              {error.regressed && <span className={[styles.chip, styles.chipOff].join(' ')}>regressed</span>}
              {error.resolved && <span className={[styles.chip, styles.chipDone].join(' ')}>resolved</span>}
              {error.source && <span className={styles.contextChip}>{error.source}</span>}
              {error.path && <span className={styles.contextChip}>{error.path}</span>}
              {error.appVersion && <span className={styles.contextChip}>{error.appVersion}</span>}
            </div>
            <p className={styles.reportTitle}>{error.message || 'No message'}</p>
            <p className={styles.quiet}>
              Last seen <span title={formatDate(error.lastSeen ?? 0)}>{describeAge(error.lastSeen ?? 0, now)}</span> by {error.lastUser ?? 'a visitor'}
              {(error.count ?? 1) > 1 && ` · first ${describeAge(error.firstSeen ?? 0, now)}`}
              {error.resolved && error.resolvedBy && ` · resolved by ${error.resolvedBy}`}
            </p>
            {error.stack && (
              <details className={styles.stackDetails}>
                <summary>Stack trace</summary>
                <pre>{error.stack}</pre>
              </details>
            )}
            {error.context && <p className={[styles.quiet, styles.mono].join(' ')}>{error.context}</p>}
            <div className={styles.reportFoot}>
              <span className={styles.quiet}>Fingerprint {error.id}</span>
              <div className={styles.inline}>
                {error.resolved
                  ? <Button size="sm" variant="quiet" onClick={() => resolve.mutate({ id: error.id!, resolved: false })}>Reopen</Button>
                  : <Button size="sm" onClick={() => resolve.mutate({ id: error.id!, resolved: true })}>Mark resolved</Button>}
              </div>
            </div>
          </li>
        ))}
      </ul>
    </div>
  );
}

function Broadcast({ api }: { api: AdminApi }) {
  const [message, setMessage] = useState('');
  const [sent, setSent] = useState<string | null>(null);
  async function submit(event: FormEvent) {
    event.preventDefault();
    await api.adminSendBroadcastMessage(message.trim());
    setSent(message.trim());
    setMessage('');
  }
  return (
    <div className={styles.card}>
      <form className={styles.signIn} onSubmit={submit}>
        <p className={styles.lede}>Every connected player sees this as a message from the server. Start it with "warn" to show it in red.</p>
        <Field label="Message" value={message} maxLength={500} onChange={(event) => setMessage(event.target.value)} />
        <div>
          <Button type="submit" variant="decision" disabled={!message.trim()}>Send to everyone</Button>
        </div>
        {sent && <p className={styles.quiet} role="status">Sent: {sent}</p>}
      </form>
    </div>
  );
}
