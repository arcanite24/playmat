import { CalendarDays, Crown, Layers, Puzzle, Skull, Users } from 'lucide-react';
import type { ReactNode } from 'react';
import { Link, Navigate } from 'react-router-dom';
import type { CareerCard } from '../../protocol/generated/views';
import { useCareerState } from '../career/careerData';
import { useArchenemy, useChallenge, useHordes, usePuzzles, useThg } from '../career/careerModesData';
import { CardArt } from '../career/Portraits';
import { registerMessages, useT } from '../i18n';
import careerMessages from '../i18n/en/career';
import styles from './ChallengesScreen.module.css';

registerMessages(careerMessages);

interface ChallengeTile {
  id: string;
  to: string;
  title: string;
  description: string;
  status: string;
  icon: ReactNode;
  cover?: CareerCard | null;
  tags: string[];
}

/**
 * Standalone Solo Challenges hub outside Career: play Hordes, Archenemy, Two-Headed Giant,
 * Weekly Challenge, and Puzzles with any personal, freeform, Commander, or Meta Library deck.
 */
export function ChallengesScreen() {
  const t = useT();
  const state = useCareerState();
  const enabled = state.data?.enabled === true;
  const hordes = useHordes(enabled);
  const archenemy = useArchenemy(enabled);
  const thg = useThg(enabled);
  const challenge = useChallenge(enabled);
  const puzzles = usePuzzles(enabled);

  if (state.isPending) {
    return <p className={styles.note}>{t('challenges.loading')}</p>;
  }
  if (!enabled) {
    return <Navigate to="/" replace />;
  }

  const hordeList = hordes.data ?? [];
  const archenemyList = archenemy.data?.encounters ?? [];
  const thgList = thg.data?.pairs ?? [];
  const puzzleList = puzzles.data ?? [];

  const tiles: ChallengeTile[] = [
    {
      id: 'hordes',
      to: '/challenges/hordes',
      title: t('career.horde.title'),
      description: t('challenges.hordes.desc'),
      status: hordeList.length > 0
        ? t('career.horde.beatenCount', { beaten: hordeList.filter((item) => item.beaten).length, total: hordeList.length })
        : '',
      icon: <Skull size={18} aria-hidden="true" />,
      cover: hordeList.find((item) => !item.beaten)?.cover ?? hordeList[0]?.cover ?? null,
      tags: [t('challenges.tag.freeDecks'), t('challenges.tag.commander'), t('challenges.tag.endless')],
    },
    {
      id: 'archenemy',
      to: '/challenges/archenemy',
      title: t('career.archenemy.title'),
      description: t('challenges.archenemy.desc'),
      status: archenemyList.length > 0
        ? t('career.horde.beatenCount', { beaten: archenemyList.filter((item) => item.beaten).length, total: archenemyList.length })
        : '',
      icon: <Crown size={18} aria-hidden="true" />,
      cover: archenemyList.find((item) => !item.beaten)?.cover ?? archenemyList[0]?.cover ?? null,
      tags: [t('challenges.tag.freeDecks'), t('challenges.tag.commander'), t('challenges.tag.planechase')],
    },
    {
      id: 'thg',
      to: '/challenges/thg',
      title: t('career.thg.title'),
      description: t('challenges.thg.desc'),
      status: thgList.length > 0
        ? t('career.horde.beatenCount', { beaten: thgList.filter((item) => item.beaten).length, total: thgList.length })
        : '',
      icon: <Users size={18} aria-hidden="true" />,
      cover: thgList.find((item) => !item.beaten)?.cover ?? thgList[0]?.cover ?? null,
      tags: [t('challenges.tag.freeDecks'), t('challenges.tag.commander'), t('challenges.tag.planechase')],
    },
    {
      id: 'challenge',
      to: '/challenges/challenge',
      title: t('career.modes.challenge'),
      description: t('challenges.weekly.desc'),
      status: challenge.data?.won ? t('career.hub.challengeWon') : challenge.data?.name ?? '',
      icon: <CalendarDays size={18} aria-hidden="true" />,
      cover: challenge.data?.cover ?? null,
      tags: [t('challenges.tag.freeDecks'), t('challenges.tag.fixedLeaderboard')],
    },
    {
      id: 'puzzles',
      to: '/challenges/puzzles',
      title: t('career.modes.puzzles'),
      description: t('challenges.puzzles.desc'),
      status: puzzleList.length > 0
        ? t('career.hub.puzzles', { solved: puzzleList.filter((item) => item.solved).length, total: puzzleList.length })
        : '',
      icon: <Puzzle size={18} aria-hidden="true" />,
      cover: null,
      tags: [t('challenges.tag.noDeckNeeded')],
    },
  ];

  return (
    <div className={styles.scroll}>
      <div className={styles.page}>
        <header className={styles.header}>
          <div className={styles.titleGroup}>
            <p className={styles.kicker}>{t('challenges.kicker')}</p>
            <h1 className={styles.title}>{t('challenges.title')}</h1>
            <p className={styles.lead}>{t('challenges.lead')}</p>
          </div>
          <Link to="/decks" className={styles.decksLink}>
            <Layers size={16} aria-hidden="true" />
            {t('challenges.manageDecks')}
          </Link>
        </header>

        <ul className={styles.grid} aria-label={t('challenges.title')}>
          {tiles.map((tile) => (
            <li key={tile.id}>
              <Link to={tile.to} className={styles.cardLink}>
                <div className={styles.cardArt}>
                  <CardArt card={tile.cover} name={tile.title} />
                  <span className={styles.iconBadge}>{tile.icon}</span>
                </div>
                <div className={styles.cardBody}>
                  <div className={styles.cardHead}>
                    <h2 className={styles.cardTitle}>{tile.title}</h2>
                    {tile.status && <span className={styles.cardStatus}>{tile.status}</span>}
                  </div>
                  <p className={styles.cardDesc}>{tile.description}</p>
                  <div className={styles.tags}>
                    {tile.tags.map((tag) => (
                      <span key={tag} className={styles.tag}>{tag}</span>
                    ))}
                  </div>
                </div>
              </Link>
            </li>
          ))}
        </ul>
      </div>
    </div>
  );
}
