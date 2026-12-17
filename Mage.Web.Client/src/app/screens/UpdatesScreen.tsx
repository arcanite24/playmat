import { ArrowLeft, ExternalLink } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import { Link, useNavigate, useParams } from 'react-router-dom';
import { APP_NAME, DISCORD_URL, SITE_UPDATES_URL } from '../brand';
import { registerMessages, useT } from '../i18n';
import messages from '../i18n/en/updates';
import { DiscordMark } from '../ui/DiscordMark';
import styles from './UpdatesScreen.module.css';

registerMessages(messages);

export interface UpdateEntry {
  slug: string;
  title: string;
  date: string;
  dateLabel: string;
  tag: string;
  version?: string;
  summary: string;
  hero?: string;
  heroAlt?: string;
  heroFit?: 'cover' | 'contain';
  bentoHtml?: string;
  bodyHtml: string;
}

type LoadState =
  | { status: 'loading' }
  | { status: 'error' }
  | { status: 'ready'; posts: UpdateEntry[] };

function isUpdateEntry(value: unknown): value is UpdateEntry {
  if (!value || typeof value !== 'object') return false;
  const v = value as Partial<UpdateEntry>;
  return typeof v.slug === 'string' && typeof v.title === 'string' && typeof v.date === 'string' && typeof v.bodyHtml === 'string';
}

/** In-app Updates & Announcements hub, built from the same Markdown/HTML posts as the public site. */
export function UpdatesScreen() {
  const { slug } = useParams<{ slug?: string }>();
  const navigate = useNavigate();
  const t = useT();
  const [state, setState] = useState<LoadState>({ status: 'loading' });
  const [activeTag, setActiveTag] = useState<string>('all');

  useEffect(() => {
    let alive = true;
    fetch('/updates/updates.json')
      .then((res) => (res.ok ? res.json() : Promise.reject(new Error(String(res.status)))))
      .then((data: unknown) => {
        if (!alive) return;
        const posts = Array.isArray(data) ? data.filter(isUpdateEntry) : [];
        setState({ status: 'ready', posts });
      })
      .catch(() => {
        if (alive) setState({ status: 'error' });
      });
    return () => {
      alive = false;
    };
  }, []);

  const tags = useMemo(() => {
    if (state.status !== 'ready') return [];
    const seen: string[] = [];
    for (const p of state.posts) {
      if (p.tag && !seen.includes(p.tag)) seen.push(p.tag);
    }
    return seen;
  }, [state]);

  const currentIndex = state.status === 'ready' && slug ? state.posts.findIndex((p) => p.slug === slug) : -1;
  const currentPost = state.status === 'ready' && currentIndex >= 0 ? state.posts[currentIndex] : null;
  const newerPost = state.status === 'ready' && currentIndex > 0 ? state.posts[currentIndex - 1] : null;
  const earlierPost = state.status === 'ready' && currentIndex >= 0 && currentIndex + 1 < state.posts.length
    ? state.posts[currentIndex + 1]
    : null;

  const filteredPosts = useMemo(() => {
    if (state.status !== 'ready') return [];
    if (activeTag === 'all') return state.posts;
    return state.posts.filter((p) => p.tag === activeTag);
  }, [state, activeTag]);

  return (
    <main className={styles.page}>
      <div className={styles.wrap}>
        <div className={styles.topBar}>
          {slug ? (
            <Link to="/updates" className={styles.back}>
              <ArrowLeft size={16} aria-hidden="true" /> {t('updates.backAll')}
            </Link>
          ) : (
            <button
              type="button"
              className={styles.back}
              onClick={() => (window.history.length > 1 ? navigate(-1) : navigate('/'))}
            >
              <ArrowLeft size={16} aria-hidden="true" /> {t('updates.back')}
            </button>
          )}
          <div className={styles.actions}>
            <a className={styles.discordBtn} href={DISCORD_URL} target="_blank" rel="noreferrer">
              <DiscordMark size={17} />
              <span>{t('updates.discord')}</span>
            </a>
            <a className={styles.quietBtn} href={SITE_UPDATES_URL} target="_blank" rel="noreferrer">
              <span>{t('updates.webArchive')}</span>
              <ExternalLink size={14} aria-hidden="true" />
            </a>
          </div>
        </div>

        {state.status === 'loading' && <p className={styles.status}>{t('updates.loading')}</p>}

        {state.status === 'error' && (
          <div className={styles.statusBox}>
            <p>{t('updates.error')}</p>
            <a className={styles.quietBtn} href={SITE_UPDATES_URL} target="_blank" rel="noreferrer">
              {t('updates.webArchive')} <ExternalLink size={14} aria-hidden="true" />
            </a>
          </div>
        )}

        {state.status === 'ready' && slug && !currentPost && (
          <div className={styles.statusBox}>
            <p>{t('updates.notFound')}</p>
            <Link className={styles.quietBtn} to="/updates">{t('updates.backAll')}</Link>
          </div>
        )}

        {state.status === 'ready' && currentPost && (
          <article className={styles.article}>
            <header className={styles.articleHead}>
              <h1>{currentPost.title}</h1>
              <div className={styles.meta}>
                <time dateTime={currentPost.date}>{currentPost.dateLabel || currentPost.date}</time>
                <span className={styles.chip}>{currentPost.tag}</span>
                {currentPost.version && <span className={`${styles.chip} ${styles.chipVersion}`}>{currentPost.version}</span>}
              </div>
              <p className={styles.lede}>{currentPost.summary}</p>
            </header>

            <div className={styles.body} dangerouslySetInnerHTML={{ __html: currentPost.bodyHtml }} />

            <nav className={styles.pager} aria-label={t('updates.allTitle')}>
              {newerPost ? (
                <Link className={styles.pagerLink} to={`/updates/${newerPost.slug}`}>
                  <span className={styles.pagerDir}>{t('updates.newer')}</span>
                  <strong>{newerPost.title}</strong>
                </Link>
              ) : <span />}
              {earlierPost && (
                <Link className={`${styles.pagerLink} ${styles.pagerNext}`} to={`/updates/${earlierPost.slug}`}>
                  <span className={styles.pagerDir}>{t('updates.earlier')}</span>
                  <strong>{earlierPost.title}</strong>
                </Link>
              )}
            </nav>
          </article>
        )}

        {state.status === 'ready' && !slug && (
          <>
            <header className={styles.hero}>
              <h1>{t('updates.title')}</h1>
              <p className={styles.lede}>{t('updates.lede', { app: APP_NAME })}</p>
            </header>

            {state.posts.length === 0 && <p className={styles.status}>{t('updates.empty')}</p>}

            {state.posts.length > 0 && (
              <section className={styles.featured} aria-labelledby="app-updates-latest">
                <div className={styles.featuredHead}>
                  <div className={styles.featuredTitle}>
                    <h2 id="app-updates-latest">
                      <Link to={`/updates/${state.posts[0].slug}`}>{state.posts[0].title}</Link>
                    </h2>
                    <div className={styles.meta}>
                      <time dateTime={state.posts[0].date}>{state.posts[0].dateLabel || state.posts[0].date}</time>
                      <span className={styles.chip}>{state.posts[0].tag}</span>
                      {state.posts[0].version && (
                        <span className={`${styles.chip} ${styles.chipVersion}`}>{state.posts[0].version}</span>
                      )}
                    </div>
                  </div>
                  <Link className={styles.decisionBtn} to={`/updates/${state.posts[0].slug}`}>
                    {t('updates.readFull')}
                  </Link>
                </div>
                <p className={styles.featuredSummary}>{state.posts[0].summary}</p>
                {state.posts[0].bentoHtml && (
                  <div className={styles.bentoHost} dangerouslySetInnerHTML={{ __html: state.posts[0].bentoHtml }} />
                )}
              </section>
            )}

            {state.posts.length > 0 && (
              <section className={styles.archive} aria-labelledby="app-updates-all">
                <div className={styles.archiveHead}>
                  <h2 id="app-updates-all">{t('updates.allTitle')}</h2>
                  {tags.length > 1 && (
                    <div className={styles.filters} role="group" aria-label={t('updates.filterAria')}>
                      <button
                        type="button"
                        className={styles.filter}
                        aria-pressed={activeTag === 'all'}
                        onClick={() => setActiveTag('all')}
                      >
                        {t('updates.filterAll')}
                      </button>
                      {tags.map((tag) => (
                        <button
                          key={tag}
                          type="button"
                          className={styles.filter}
                          aria-pressed={activeTag === tag}
                          onClick={() => setActiveTag(tag)}
                        >
                          {tag}
                        </button>
                      ))}
                    </div>
                  )}
                </div>

                <div className={styles.grid}>
                  {filteredPosts.map((post) => (
                    <article key={post.slug} className={styles.card}>
                      {post.hero && (
                        <img
                          className={`${styles.cardImg} ${post.heroFit === 'contain' ? styles.cardImgContain : ''}`}
                          src={post.hero}
                          alt={post.heroAlt || post.title}
                          loading="lazy"
                          decoding="async"
                        />
                      )}
                      <header className={styles.cardHead}>
                        <h3>
                          <Link className={styles.cardLink} to={`/updates/${post.slug}`}>{post.title}</Link>
                        </h3>
                        <div className={styles.meta}>
                          <time dateTime={post.date}>{post.dateLabel || post.date}</time>
                          <span className={styles.chip}>{post.tag}</span>
                          {post.version && <span className={`${styles.chip} ${styles.chipVersion}`}>{post.version}</span>}
                        </div>
                      </header>
                      <p>{post.summary}</p>
                      <footer>
                        <span className={styles.cardCta} aria-hidden="true">{t('updates.open')} &rarr;</span>
                      </footer>
                    </article>
                  ))}
                </div>
              </section>
            )}
          </>
        )}

        <footer className={styles.foot}>
          <Link to="/">{t('updates.backTo', { app: APP_NAME })}</Link>
        </footer>
      </div>
    </main>
  );
}
