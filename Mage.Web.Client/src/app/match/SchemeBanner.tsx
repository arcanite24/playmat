import { ScrollText, X } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { decodeEntities } from '../../core/game/entities';
import type { ChatMessage, GameView } from '../../protocol/generated/views';
import { events } from '../connection';
import { useMatchUi } from './matchUi';
import styles from './MatchStage.module.css';

export interface ActiveSchemeInfo {
  name?: string;
  text?: string;
}

const SCHEME_RE = /Scheme in motion\s*(?::|\u2014|-)\s*([^:]+):\s*(.+)$/i;
const SCHEME_AUTO_DISMISS_MS = 7500;

/** Parses a chat/log line for an Archenemy Scheme trigger from either the Java or Rust engine. */
function parseSchemeMessage(raw: string | undefined): { name: string; text: string } | null {
  const clean = decodeEntities((raw ?? '').replace(/<[^>]+>/g, '')).replace(/\s+/g, ' ').trim();
  const match = SCHEME_RE.exec(clean);
  if (!match) return null;
  const name = match[1].trim();
  const text = match[2].trim();
  return name && text ? { name, text } : null;
}

/**
 * Dramatic Archenemy Scheme reveal banner (#716): listens to both structured `GameView.activeScheme`
 * metadata and game chat/status events from Java ("Scheme in motion \u2014 <Name>: <Text>") or Rust
 * ("Scheme in motion: <Name>: <Text>"), displays the Scheme prominently across the top of the
 * table, pauses auto-dismiss on hover/focus, and stores the active Scheme in match UI state so
 * resulting prompts (like discard choices) can display clear scheme context.
 */
export function SchemeBanner({ view }: { view?: GameView | null }) {
  const active = useMatchUi((state) => state.activeScheme);
  const setActiveScheme = useMatchUi((state) => state.setActiveScheme);
  const [held, setHeld] = useState(false);
  const seq = useRef(0);
  const viewScheme = (view as (GameView & { activeScheme?: ActiveSchemeInfo | null }) | null | undefined)?.activeScheme ?? null;
  const lastViewKey = useRef<string | null>(null);

  useEffect(() => {
    const name = viewScheme?.name?.trim();
    const text = viewScheme?.text?.trim() ?? '';
    if (!name) {
      lastViewKey.current = null;
      return;
    }
    const sig = `${name}|${text}`;
    if (lastViewKey.current === sig) return;
    lastViewKey.current = sig;
    const key = ++seq.current;
    setActiveScheme({ key, name, text });
  }, [viewScheme?.name, viewScheme?.text, setActiveScheme]);

  useEffect(() => {
    const stop = events.on('CHATMESSAGE', (message: ChatMessage) => {
      const parsed = parseSchemeMessage(message?.message);
      if (!parsed) return;
      const key = ++seq.current;
      setActiveScheme({ key, name: parsed.name, text: parsed.text });
    });
    return () => {
      stop();
    };
  }, [setActiveScheme]);

  const pinnedByView = Boolean(viewScheme?.name?.trim());
  useEffect(() => {
    if (!active || held || pinnedByView) return;
    const key = active.key;
    const timer = window.setTimeout(() => {
      const current = useMatchUi.getState().activeScheme;
      if (current?.key === key) setActiveScheme(null);
    }, SCHEME_AUTO_DISMISS_MS);
    return () => window.clearTimeout(timer);
  }, [active, held, pinnedByView, setActiveScheme]);

  if (!active) return null;

  return (
    <aside
      className={styles.schemeBanner}
      role="status"
      aria-live="polite"
      aria-label={`Scheme in motion: ${active.name}`}
      onPointerEnter={() => setHeld(true)}
      onPointerLeave={() => setHeld(false)}
      onFocus={() => setHeld(true)}
      onBlur={() => setHeld(false)}
    >
      <span className={styles.schemeIcon} aria-hidden="true"><ScrollText size={18} /></span>
      <div className={styles.schemeBody}>
        <span className={styles.schemeKicker}>Scheme in Motion</span>
        <b className={styles.schemeName}>{active.name}</b>
        <p className={styles.schemeText}>{active.text}</p>
      </div>
      <button type="button" className={styles.schemeClose} aria-label="Dismiss scheme banner" onClick={() => setActiveScheme(null)}>
        <X size={15} aria-hidden="true" />
      </button>
    </aside>
  );
}
