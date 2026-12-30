import { useState } from 'react';
import { SIGNATURES, type Ink, type Primitive } from '../match/cardVfx';
import { commanderPalette, type CommanderCastEvent } from '../match/commanderCast';
import { CommanderCastStage } from '../match/CommanderCastOverlay';
import { SignatureVfx } from '../match/SignatureVfx';
import { lifetimeOf, type SignatureEffect } from '../match/signatureShapes';

/**
 * Dev builds only (/dev/vfx): the signature effects on a mock table, to look at and tune them without a game.
 * A stack spot at the right, the caster's plate at the bottom, the opponent's at the top, three cards between.
 */

const WIDTH = 1600;
const HEIGHT = 900;
const STACK = { x: 1380, y: 440 };
const ME = { x: 800, y: 820 };
const THEM = { x: 800, y: 80 };
const CARDS = [{ x: 560, y: 300 }, { x: 800, y: 300 }, { x: 1040, y: 300 }];

const PRIMITIVES: Primitive[] = ['lightning', 'fire', 'beam', 'counter', 'sweep', 'tendrils', 'growth', 'halo', 'bounce', 'insight', 'mill', 'mind', 'ritual', 'summon', 'drain', 'claws'];
const INKS: Ink[] = ['red', 'blue', 'black', 'white', 'green', 'gold', 'void', 'mana'];

const DEFAULT_INKS: Record<Primitive, Ink> = {
  lightning: 'red',
  fire: 'red',
  beam: 'white',
  counter: 'blue',
  sweep: 'white',
  tendrils: 'black',
  growth: 'green',
  halo: 'gold',
  bounce: 'blue',
  insight: 'blue',
  mill: 'blue',
  mind: 'void',
  ritual: 'mana',
  summon: 'gold',
  drain: 'black',
  claws: 'green',
};

const COMMANDER_PRESETS: Record<string, { name: string; color: Record<string, boolean>; power: string; toughness: string }> = {
  W: { name: 'Giada, Font of Hope', color: { white: true }, power: '2', toughness: '2' },
  U: { name: 'Talrand, Sky Summoner', color: { blue: true }, power: '2', toughness: '2' },
  B: { name: 'K\'rrik, Son of Yawgmoth', color: { black: true }, power: '2', toughness: '2' },
  R: { name: 'Krenko, Mob Boss', color: { red: true }, power: '3', toughness: '3' },
  G: { name: 'Selvala, Heart of the Wilds', color: { green: true }, power: '2', toughness: '3' },
  M: { name: 'Atraxa, Grand Unifier', color: { white: true, blue: true, black: true, green: true }, power: '7', toughness: '7' },
  C: { name: 'Zhulodok, Void Gorger', color: {}, power: '7', toughness: '4' },
};

let nextKey = 1;

export function VfxGallery() {
  const [effects, setEffects] = useState<SignatureEffect[]>([]);
  const [name, setName] = useState('Lightning Bolt');
  const [ink, setInk] = useState<Ink | ''>('');
  const [big, setBig] = useState(false);
  // keep effects on the table (paused with document.getAnimations() for a screenshot)
  const [hold, setHold] = useState(false);
  const [cmdIdentity, setCmdIdentity] = useState<keyof typeof COMMANDER_PRESETS>('M');
  const [cmdCasts, setCmdCasts] = useState(1);
  const [cmdEvent, setCmdEvent] = useState<CommanderCastEvent | null>(null);
  const play = (fx: Primitive, effectInk: Ink, big: boolean) => {
    const targets = fx === 'counter' ? [{ x: STACK.x, y: STACK.y - 90 }] : fx === 'mill' || fx === 'mind' ? [THEM] : fx === 'lightning' || fx === 'fire' ? [THEM, CARDS[2]] : [CARDS[1]];
    const effect: SignatureEffect = {
      key: nextKey++, fx, ink: effectInk, big, from: STACK, caster: ME, targets,
      spills: fx === 'mill' ? [{ at: THEM, count: big ? 10 : 4 }] : [], width: WIDTH, height: HEIGHT,
    };
    setEffects((current) => [...current, effect]);
    if (!hold) setTimeout(() => setEffects((current) => current.filter((item) => item.key !== effect.key)), lifetimeOf(effect));
  };
  const playCommander = () => {
    const preset = COMMANDER_PRESETS[cmdIdentity];
    const event: CommanderCastEvent = {
      key: `cmd-${nextKey++}`,
      id: `cmd-${nextKey}`,
      cardId: preset.name,
      name: preset.name,
      card: { id: preset.name, name: preset.name, color: preset.color, power: preset.power, toughness: preset.toughness },
      ownerId: 'me',
      casterName: 'You',
      isMe: true,
      casts: cmdCasts,
      tax: Math.max(0, (cmdCasts - 1) * 2),
      palette: commanderPalette({ color: preset.color }),
    };
    setCmdEvent(event);
    if (!hold) {
      setTimeout(() => setCmdEvent((current) => (current?.key === event.key ? null : current)), 1900);
    }
  };
  const card = SIGNATURES.get(name);
  return (
    <main style={{ padding: 16, background: '#101512', color: '#eee', minHeight: '100vh', fontFamily: 'system-ui' }}>
      <h1 style={{ fontSize: 20, margin: '0 0 8px' }}>Signature effects</h1>
      <div style={{ display: 'flex', flexWrap: 'wrap', gap: 6, marginBottom: 8 }}>
        <label>Ink <select value={ink} onChange={(event) => setInk(event.target.value as Ink | '')}>
          <option value="">default</option>
          {INKS.map((option) => <option key={option}>{option}</option>)}
        </select></label>
        <label><input type="checkbox" checked={big} onChange={(event) => setBig(event.target.checked)} /> Big</label>
        <label><input type="checkbox" checked={hold} onChange={(event) => setHold(event.target.checked)} /> Hold</label>
        <button type="button" onClick={() => { setEffects([]); setCmdEvent(null); }}>Clear</button>
        {PRIMITIVES.map((fx) => <button key={fx} type="button" onClick={() => play(fx, ink || DEFAULT_INKS[fx], big)}>{fx}</button>)}
        <label>Card <input list="vfx-cards" value={name} onChange={(event) => setName(event.target.value)} /></label>
        <datalist id="vfx-cards">{[...SIGNATURES.keys()].map((key) => <option key={key} value={key} />)}</datalist>
        <button type="button" disabled={!card} onClick={() => card && play(card.fx, ink || card.ink, !!card.big)}>Cast {card ? `(${card.fx}, ${card.ink}${card.big ? ', big' : ''})` : '(not listed)'}</button>
      </div>
      <div style={{ display: 'flex', flexWrap: 'wrap', alignItems: 'center', gap: 8, marginBottom: 8 }}>
        <strong>Commander Cast</strong>
        <label>Identity <select value={cmdIdentity} onChange={(event) => setCmdIdentity(event.target.value as keyof typeof COMMANDER_PRESETS)}>
          {Object.entries(COMMANDER_PRESETS).map(([code, preset]) => <option key={code} value={code}>{code}: {preset.name}</option>)}
        </select></label>
        <label>Cast # <select value={cmdCasts} onChange={(event) => setCmdCasts(Number(event.target.value))}>
          <option value={1}>1 (first cast)</option>
          <option value={2}>2 (+2 tax)</option>
          <option value={3}>3 (+4 tax)</option>
        </select></label>
        <button type="button" onClick={playCommander}>Trigger Commander Cast</button>
      </div>
      <div data-testid="vfx-table" style={{ position: 'relative', width: WIDTH, height: HEIGHT, background: 'radial-gradient(#24403f, #0d1716)', borderRadius: 12, overflow: 'hidden' }}>
        {[THEM, ME].map((plate, index) => <span key={index} style={{ position: 'absolute', left: plate.x - 60, top: plate.y - 40, width: 120, height: 80, borderRadius: 40, background: '#3e3a2a' }} />)}
        {CARDS.map((point, index) => <span key={index} style={{ position: 'absolute', left: point.x - 63, top: point.y - 88, width: 126, height: 176, borderRadius: 8, background: '#5a4a3a', border: '2px solid #2a2015' }} />)}
        <span style={{ position: 'absolute', left: STACK.x - 63, top: STACK.y - 88, width: 126, height: 176, borderRadius: 8, background: '#2a3a5a' }} />
        <div style={{ position: 'absolute', inset: 0, pointerEvents: 'none' }}><SignatureVfx effects={effects} /></div>
        {cmdEvent && <CommanderCastStage key={cmdEvent.key} event={cmdEvent} hold={hold} />}
      </div>
    </main>
  );
}
