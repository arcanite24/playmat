import { ArrowLeft } from 'lucide-react';
import { lazy, Suspense, type ComponentType, type LazyExoticComponent } from 'react';
import { Link, Navigate, useParams } from 'react-router-dom';
import { registerMessages, useT } from '../i18n';
import careerMessages from '../i18n/en/career';
import styles from './ChallengesScreen.module.css';

registerMessages(careerMessages);

const SCREENS: Record<string, LazyExoticComponent<ComponentType>> = {
  hordes: lazy(() => import('../career/CareerHordesScreen').then((m) => ({ default: m.CareerHordesScreen }))),
  archenemy: lazy(() => import('../career/CareerArchenemyScreen').then((m) => ({ default: m.CareerArchenemyScreen }))),
  thg: lazy(() => import('../career/CareerThgScreen').then((m) => ({ default: m.CareerThgScreen }))),
  challenge: lazy(() => import('../career/CareerChallengeScreen').then((m) => ({ default: m.CareerChallengeScreen }))),
  puzzles: lazy(() => import('../career/CareerPuzzlesScreen').then((m) => ({ default: m.CareerPuzzlesScreen }))),
};

export function ChallengesRoute() {
  const t = useT();
  const { mode = '' } = useParams();
  const Screen = Object.hasOwn(SCREENS, mode) ? SCREENS[mode] : null;
  if (!Screen) return <Navigate to="/challenges" replace />;
  return (
    <div className={styles.routeWrap}>
      <div className={styles.subBar}>
        <Link to="/challenges" className={styles.backLink}>
          <ArrowLeft size={16} aria-hidden="true" />
          <span>{t('challenges.back')}</span>
        </Link>
      </div>
      <div className={styles.routeBody}>
        <Suspense fallback={null}>
          <Screen />
        </Suspense>
      </div>
    </div>
  );
}
