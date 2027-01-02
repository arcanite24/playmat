import { StrictMode, useEffect } from 'react';
import { createRoot } from 'react-dom/client';
import { QueryClientProvider } from '@tanstack/react-query';
import * as Tooltip from '@radix-ui/react-tooltip';
import { createBrowserRouter, Navigate, Outlet, RouterProvider, useLocation, useNavigate } from 'react-router-dom';
import './styles/base.css';
import { installGlobalErrorHandlers, recentErrors, setReporter } from '../core/telemetry/reporter';
import { api, rpc } from './connection';
import { AppShell } from './AppShell';
import { i18nReady } from './i18n';
import { queryClient } from './queries';
import { ImportRoute } from './decks/import/ImportRoute';
import { HomeScreen } from './screens/HomeScreen';
import { LoginScreen } from './screens/LoginScreen';
import { RequestDialog } from './RequestDialog';
import { RouteError } from './screens/RouteError';
import { useEvents } from './stores/events';
import { useGames } from './stores/games';
import { usePlay } from './stores/play';
import { useSession } from './stores/session';
import './stores/lobby';
import './stores/settings';
import './stores/social';
import './stores/toasts';
import { notify } from './stores/toasts';
import './career/progressionEvents';
import { NATIVE_APP } from './brand';
import { imageResolver } from '../core/images/useCardImage';

/** Screens that need a signed-in player; also opens games when the server starts them. */
function SignedIn() {
  const phase = useSession((state) => state.phase);
  const navigate = useNavigate();
  const latestGameId = useGames((state) => state.latestGameId);
  const location = useLocation();

  useEffect(() => {
    if (!latestGameId) return;
    usePlay.setState({ phase: 'idle', tableId: null });
    navigate(`/game/${latestGameId}`);
  }, [latestGameId, navigate]);

  // drafts, deck building and tournaments move the player along as the server advances them
  const redirect = useEvents((state) => state.redirect);
  useEffect(() => {
    if (!redirect) return;
    useEvents.getState().clearRedirect();
    navigate(redirect);
  }, [redirect, navigate]);

  // come back here after signing in (pure-local offline solo games bypass server sign-in)
  const sessions = useGames((state) => state.sessions);
  const isOfflineGame = location.pathname.startsWith('/game/offline-') && Boolean(sessions[location.pathname.slice(6)]);
  if (phase !== 'signedIn' && !isOfflineGame) return <Navigate to="/login" replace state={{ from: location.pathname + location.search + location.hash }} />;
  return (
    <>
      <Outlet />
      <RequestDialog />
    </>
  );
}

// deck sync loads with the first sign-in: servers with accounts keep each account's decks; and the look opponents see
useSession.subscribe((state) => {
  if (state.phase === 'signedIn') {
    void import('./stores/deckSync');
    void import('./support/lookSync');
  }
});

// iPhone and iPad (the only browsers with navigator.standalone) zoom the page in on a text field under 16px and leave it
// that way. A maximum scale stops that; they still let the player pinch to zoom. Elsewhere it would block pinching.
if ('standalone' in navigator) {
  document.querySelector('meta[name="viewport"]')?.setAttribute('content', 'width=device-width, initial-scale=1.0, maximum-scale=1.0, viewport-fit=cover');
}

// uncaught errors and unhandled rejections are reported (to the console by default) and kept for debugging
installGlobalErrorHandlers();
// lazy-attach online Browser Neural AI bridge on the first AI_EVAL_REQ event so entry bundle stays lean
let browserAiBridgeReady = false;
rpc.onEvent((event) => {
  const method = event.method as string;
  if (browserAiBridgeReady || (method !== 'AI_EVAL_REQ' && method !== 'AI_EVAL_FALLBACK')) return;
  browserAiBridgeReady = true;
  void import('../core/ai/browserAiManager').then(({ attachBrowserAiBridge, handleBrowserAiEvent }) => {
    const onFallback = ({ reason }: { reason: string }) => {
      notify(
        reason === 'timeout'
          ? 'Browser AI timed out; switched to server AI for the rest of this game.'
          : 'Browser AI unavailable; switched to server AI for the rest of this game.',
        'info',
      );
    };
    attachBrowserAiBridge(rpc, onFallback);
    handleBrowserAiEvent(rpc, event, onFallback);
  });
});
// sent to the game server too, while connected (lazy chunk keeps the entry lean; buffered startup errors flush on attach)
void import('../core/telemetry/serverReporter').then(({ recoverStaleChunk, serverReporter }) => {
  const forward = serverReporter(
    (payload) => (rpc.getStatus() === 'open' ? api.clientReportError(payload) : Promise.resolve(false)),
    { path: () => window.location.pathname, userAgent: navigator.userAgent, appVersion: import.meta.env.VITE_APP_VERSION, onStaleChunk: recoverStaleChunk },
  );
  setReporter(forward);
  for (const report of recentErrors()) forward(report);
}).catch(() => undefined);

// installable app with an offline shell; the dev server has no service worker, and the Android app ships its shell
if (import.meta.env.PROD && !NATIVE_APP && 'serviceWorker' in navigator) {
  window.addEventListener('load', () => void import('./pwa').then((m) => m.registerServiceWorker()));
}

const router = createBrowserRouter([
  { path: '/login', element: <LoginScreen /> },
  // an invite link to a contributors-only server: registration with the invite filled in
  { path: '/join', element: <LoginScreen /> },
  // back from Sign in with GitHub
  { path: '/auth/github', element: <LoginScreen /> },
  // back from Sign in with the identity provider (OpenID Connect)
  { path: '/auth/oidc', element: <LoginScreen /> },
  // credits and legal notices, readable before signing in
  { path: '/about', lazy: () => import('./screens/AboutScreen').then((m) => ({ Component: m.AboutScreen })) },
  { path: '/updates', lazy: () => import('./screens/UpdatesScreen').then((m) => ({ Component: m.UpdatesScreen })) },
  { path: '/updates/:slug', lazy: () => import('./screens/UpdatesScreen').then((m) => ({ Component: m.UpdatesScreen })) },
  { path: '/privacy', lazy: () => import('./screens/LegalScreen').then((m) => ({ Component: m.PrivacyScreen })) },
  { path: '/terms', lazy: () => import('./screens/LegalScreen').then((m) => ({ Component: m.TermsScreen })) },
  // the month's server costs and supporting them, readable before signing in
  { path: '/support', lazy: () => import('./support/SupportScreen').then((m) => ({ Component: m.SupportScreen })) },
  // Mana@Home public self-play swarm tracker, readable without signing in
  { path: '/swarm', lazy: () => import('./swarm/SwarmScreen').then((m) => ({ Component: m.SwarmScreen })) },
  { path: '/swarm/contributors/:name', lazy: () => import('./swarm/SwarmScreen').then((m) => ({ Component: m.SwarmScreen })) },
  { path: '/swarm/:section', lazy: () => import('./swarm/SwarmScreen').then((m) => ({ Component: m.SwarmScreen })) },
  { path: '/admin', lazy: () => import('./admin/AdminScreen').then((m) => ({ Component: m.AdminScreen })) },
  // dev builds only: every signature effect on a mock table (#226)
  ...(import.meta.env.DEV ? [{ path: '/dev/vfx', lazy: () => import('./dev/VfxGallery').then((m) => ({ Component: m.VfxGallery })) }] : []),
  // dev builds only: combat and board effects on a scripted match (#413)
  ...(import.meta.env.DEV ? [{ path: '/dev/combat', lazy: () => import('./dev/CombatScene').then((m) => ({ Component: m.CombatScene })) }] : []),
  // dev builds only: Atelier custom art treatments & WebGL2 finish lab
  ...(import.meta.env.DEV ? [
    { path: '/dev/atelier', lazy: () => import('./career/AtelierLabScreen').then((m) => ({ Component: m.AtelierLabScreen })) },
    { path: '/atelier', lazy: () => import('./career/AtelierLabScreen').then((m) => ({ Component: m.AtelierLabScreen })) },
  ] : []),
  {
    element: <SignedIn />,
    errorElement: <RouteError />,
    children: [
      // the heavier screens load when first opened
      { path: '/game/:gameId', lazy: () => import('./screens/GameScreen').then((m) => ({ Component: m.GameScreen })) },
      { path: '/draft/:draftId', lazy: () => import('./events/DraftScreen').then((m) => ({ Component: m.DraftScreen })) },
      { path: '/build/:tableId', lazy: () => import('./events/BuildScreen').then((m) => ({ Component: m.BuildScreen })) },
      { path: '/review/:gameId', lazy: () => import('./review/ReviewScreen').then((m) => ({ Component: m.ReviewScreen })) },
      { path: '/replay/:gameId', lazy: () => import('./replay/ReplayScreen').then((m) => ({ Component: m.ReplayScreen })) },
      {
        element: <AppShell />,
        errorElement: <RouteError />,
        children: [
          { path: '/', element: <HomeScreen /> },
          { path: '/decks', lazy: () => import('./screens/DecksScreen').then((m) => ({ Component: m.DecksScreen })) },
          { path: '/import', element: <ImportRoute /> },
          { path: '/decks/:deckId', lazy: () => import('./decks/DeckBuilderScreen').then((m) => ({ Component: m.DeckBuilderScreen })) },
          { path: '/events', lazy: () => import('./screens/EventsScreen').then((m) => ({ Component: m.EventsScreen })) },
          { path: '/event/:tournamentId', lazy: () => import('./events/EventScreen').then((m) => ({ Component: m.EventScreen })) },
          { path: '/tables', lazy: () => import('./screens/TablesScreen').then((m) => ({ Component: m.TablesScreen })) },
          // an invite link; signing in first comes back here
          { path: '/join/:tableId', lazy: () => import('./screens/JoinScreen').then((m) => ({ Component: m.JoinScreen })) },
          // Career: opt-in single player with its own collection, offered by servers with accounts
          // Career: opt-in single player with its own collection, offered by servers with accounts. Its screens share one
          // full-bleed shell (the scene, the HUD, menu navigation, the music), so the app's own header steps aside
          {
            path: '/career',
            lazy: () => import('./career/CareerShell').then((m) => ({ Component: m.CareerShell })),
            children: [
              { index: true, lazy: () => import('./career/CareerScreen').then((m) => ({ Component: m.CareerScreen })) },
              { path: 'opponents', lazy: () => import('./career/CareerOpponentsScreen').then((m) => ({ Component: m.CareerOpponentsScreen })) },
              { path: 'deck', lazy: () => import('./career/CareerDeckScreen').then((m) => ({ Component: m.CareerDeckScreen })) },
              { path: 'collection', lazy: () => import('./career/CareerCollectionScreen').then((m) => ({ Component: m.CareerCollectionScreen })) },
              { path: 'shop', lazy: () => import('./career/CareerShopScreen').then((m) => ({ Component: m.CareerShopScreen })) },
              { path: 'capsules', lazy: () => import('./career/capsules/CapsuleShopScreen').then((m) => ({ Component: m.CapsuleShopScreen })) },
              { path: 'capsules/:machine', lazy: () => import('./career/capsules/CapsuleShopScreen').then((m) => ({ Component: m.CapsuleShopScreen })) },
              { path: 'progress', lazy: () => import('./career/CareerProgressScreen').then((m) => ({ Component: m.CareerProgressScreen })) },
              { path: 'rewards', lazy: () => import('./career/CareerResultsScreen').then((m) => ({ Component: m.CareerRewardsScreen })) },
              // Career modes (M9): campaign, puzzles, gauntlet, sealed and draft, the weekly challenge; each screen lazy on its own
              // the format schools (M11): the academy's hall, and each school's campaign
              { path: 'ranked', lazy: () => import('./career/CareerRankedScreen').then((m) => ({ Component: m.CareerRankedScreen })) },
              { path: 'league', lazy: () => import('./career/CareerLeagueScreen').then((m) => ({ Component: m.CareerLeagueScreen })) },
              { path: 'league/deck/:deckId', lazy: () => import('./career/LeagueDeckScreen').then((m) => ({ Component: m.LeagueDeckScreen })) },
              { path: 'academy', lazy: () => import('./career/CareerAcademyScreen').then((m) => ({ Component: m.CareerAcademyScreen })) },
              { path: 'academy/:school', lazy: () => import('./career/CareerAcademyScreen').then((m) => ({ Component: m.CareerAcademyScreen })) },
              { path: ':mode', lazy: () => import('./career/CareerModesRoute').then((m) => ({ Component: m.CareerModesRoute })) },
            ],
          },
          { path: '/train', lazy: () => import('./train/TrainScreen').then((m) => ({ Component: m.TrainScreen })) },
          { path: '/train/:tool', lazy: () => import('./train/TrainScreen').then((m) => ({ Component: m.TrainScreen })) },
          { path: '/challenges', lazy: () => import('./screens/ChallengesScreen').then((m) => ({ Component: m.ChallengesScreen })) },
          { path: '/challenges/:mode', lazy: () => import('./screens/ChallengesRoute').then((m) => ({ Component: m.ChallengesRoute })) },
          { path: '/collection', lazy: () => import('./career/CosmeticCollectionScreen').then((m) => ({ Component: m.CosmeticCollectionScreen })) },
          { path: '/guide', lazy: () => import('./screens/GuideScreen').then((m) => ({ Component: m.GuideScreen })) },
          { path: '/history', lazy: () => import('./history/HistoryScreen').then((m) => ({ Component: m.HistoryScreen })) },
        ],
      },
    ],
  },
  { path: '*', element: <Navigate to="/" replace /> },
]);

/** How long the first paint waits for the stored picture links; past it, cards learn their pictures as they arrive. */
const PICTURE_LINKS_WAIT_MS = 400;
const resolver = imageResolver();
// kick off /data/scryfall-links.json immediately in parallel with IndexedDB hydration
resolver.linksLoaded();
const pictureLinks = Promise.race([resolver.ready, new Promise<void>((resolve) => setTimeout(resolve, PICTURE_LINKS_WAIT_MS))]);

// a Spanish (or other non-English) player's catalog loads first, so the first paint is already in their language; and
// the picture links stored on this device, so a card already seen shows its picture on the first frame, not a blank
// controller support loads on first gamepad connection, keeping the initial bundle lean for other inputs
if (typeof navigator !== 'undefined' && typeof navigator.getGamepads === 'function') {
  let gamepadLoaded = false;
  const bootGamepad = () => {
    if (gamepadLoaded) return;
    gamepadLoaded = true;
    void import('./ui/gamepad').then((module) => module.startGamepad());
  };
  window.addEventListener('gamepadconnected', bootGamepad, { once: true });
  try {
    if (navigator.getGamepads().some(Boolean)) bootGamepad();
  } catch {
    // restricted browsing contexts can refuse getGamepads()
  }
}

void Promise.all([i18nReady, pictureLinks]).then(() => {
  void import('./ui/globalKeybinds').then((module) => module.startGlobalKeybinds());
  createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <QueryClientProvider client={queryClient}>
      <Tooltip.Provider delayDuration={300}>
        <RouterProvider router={router} />
      </Tooltip.Provider>
    </QueryClientProvider>
  </StrictMode>,
);
});
