import { MIN_TALL_HEIGHT, STAGE_HEIGHT, type StageContextValue } from './stageContext';

/** Where a player's two rows of permanents sit, and how big their cards may grow. */
export interface RowsPlacement {
  left: number;
  width: number;
  frontTop: number;
  backTop: number;
  /** ideal card widths: creatures (front) and lands and other permanents (back) */
  frontIdeal: number;
  backIdeal: number;
}

/**
 * The match's zones in stage pixels, for the stage's layout. Wide (a desktop, a tablet on its side): seats on the
 * left, the stack and decision corner on the right, the battlefield between. Tall (a tablet held upright): both
 * players' rows span the stage; the opponent's seat and piles are a band along the top, yours a band above your hand
 * at the bottom, and the turn and stack sit between the two battlefields.
 */
export interface MatchLayout {
  tall: boolean;
  /** the battlefield's horizontal span */
  fieldLeft: number;
  fieldWidth: number;
  me: RowsPlacement;
  /** a single opponent's rows; several opponents share `fieldWidth` in columns */
  them: (index: number, count: number) => RowsPlacement;
  /** the line between the two halves of the table */
  seam: number;
  /** a hand card dragged above this line is played */
  playLine: number;
  /**
   * your seat: wide, anchored by its bottom-left corner (`bottom` from the stage's bottom edge), so it grows upward as
   * counters, commander damage and floating mana arrive instead of off the stage; tall, by its top-left corner
   */
  myPlate: { left: number; top?: number; bottom?: number };
  /** your piles (top-left corner) */
  myPiles: { left: number; top: number };
  /** the opponent's seat: index among `count` opponents */
  theirPlate: (index: number, count: number) => { left: number; top: number };
  theirPiles: { left: number; top: number };
  /** the centre of an opponent's hidden hand along the top edge */
  hiddenHandX: (index: number, count: number) => number;
  /** where a resolving stack object bursts (the top of the stack) */
  stackPoint: { x: number; y: number };
  /** tall: the stack while you choose targets, between the battlefields instead of over the opponent's creatures */
  stackAside: { top: number; width: number } | null;
  /**
   * a phone held upright: the height of a row of its own for the decision buttons, between your seat and your hand; 0
   * where they fit beside your seat
   */
  actionRow: number;
  /** tall: how much higher than usual the hand stands, so more of each card shows */
  handRaise: number;
  /** the hand keeps this far from the stage's right edge: wide, clear of the decision corner */
  handClearRight: number;
  /** the least a hand card shows beside the next one before the hand scrolls instead: on a phone, enough for a finger */
  handMinSpread: number;
  /** kept free at each end of a hand that doesn't scroll, for the lean of its outermost cards (a phone has no room to spare) */
  handLean: number;
  /** a hand card's width: HAND_CARD_WIDTH, grown by the "Match size" setting */
  handCard: number;
}

/**
 * Settings, "Match size" (#147): how much bigger than usual the creatures and the hand are drawn, for reading a match
 * on a laptop screen. The wide layout pays for it with the room above the opponent's lands, so nothing else moves.
 */
export type MatchSize = 'fit' | 'larger' | 'largest';
export const MATCH_SIZE_SCALE: Record<MatchSize, number> = { fit: 1, larger: 1.11, largest: 1.22 };

/** A hand card's width in stage pixels. */
export const HAND_CARD_WIDTH = 168;
/** The hand's fan: cards at most this far apart, the fan at most HAND_FAN + a card wide, cards at least this far apart. */
const HAND_MAX_SPREAD = HAND_CARD_WIDTH * 0.78;
const HAND_FAN = 1000;
const HAND_MIN_SPREAD = 36;

/**
 * Where the hand's fan sits along the bottom edge: centred on the stage when it can be, moved over (and fanned
 * tighter, if it must) to keep between `clearLeft` (a crowded seat) and `clearRight` (the decision corner). When even
 * the tightest fan can't fit (a storm or Commander hand of dozens), the fan keeps its tightest spread and is seen
 * through a window that fills the room between them, and scrolls. `center` is the window's middle, `view` its width,
 * `width` the whole fan's, `spread` the step between cards. `minSpread` is that tightest spread; `lean` is kept free at
 * each end of a fan that doesn't scroll (one that does lies flat).
 */
export function placeHand(count: number, stageWidth: number, clearLeft = 0, clearRight = 0, cardWidth = HAND_CARD_WIDTH, minSpread = HAND_MIN_SPREAD, lean = 0): { center: number; spread: number; width: number; view: number } {
  // bigger cards (the "Match size" setting) overlap more instead of fanning wider, so the fan's tilted ends stay clear
  // of your seat and the decision corner
  const natural = Math.min(HAND_MAX_SPREAD * (cardWidth / HAND_CARD_WIDTH), HAND_FAN / Math.max(1, count));
  const room = stageWidth - clearLeft - clearRight;
  const fit = count > 1 ? (room - 2 * lean - cardWidth) / (count - 1) : natural;
  const spread = Math.max(minSpread, Math.min(natural, fit));
  const width = spread * Math.max(0, count - 1) + cardWidth;
  const view = Math.min(width, Math.max(cardWidth, room));
  const center = Math.max(clearLeft + view / 2, Math.min(stageWidth / 2, stageWidth - clearRight - view / 2));
  return { center, spread, width, view };
}

/** The wide layout's columns: seats on the left, stack and decision corner on the right. */
const FIELD_LEFT = 300;
/** wide: your seat's margin from the stage's bottom-left corner */
const WIDE_SEAT_MARGIN = 24;
/** wide: the decision corner (ActionCluster: 420 wide, 40 from the edge) and a gap */
const WIDE_CORNER = 472;
const FIELD_RIGHT_MARGIN = 470;
/** multiplayer: each opponent's seat (plate, counters) in the left column, this far apart */
const SEAT_SPACING = 172;
/**
 * A wide stage taller than 1080 (a 16:10 or 4:3 window) splits its extra height between the two halves; each half
 * spends most of it on bigger cards and the rest on the gaps between the rows.
 */
const WIDE_EXTRA_FRONT = 0.2;
const WIDE_EXTRA_BACK = 0.15;
/**
 * wide: how far a bigger match size may lift the opponent's rows into the room above their lands (their hidden hand
 * peeks down to about 50). Both creature rows grow out of it, so a creature grows at most half of it in height:
 * any more would push your lands down into your seat.
 */
const WIDE_TOP_SLACK = 96;
const WIDE_MAX_FRONT_GROWTH = Math.floor(WIDE_TOP_SLACK / 2 / (88 / 63));

/** The tall layout: margins, the bands above and below the battlefield, and the rows between them. */
const TALL_MARGIN = 24;
const TALL_TOP_BAND = 215;
/** your seat, piles and decision corner, above the hand */
const TALL_BOTTOM_BAND = 180;
/** the hand's visible edge at the bottom of the stage */
const TALL_HAND = 130;
const TALL_ROW_GAP = 10;
const TALL_FRONT_IDEAL = 140;
const TALL_BACK_IDEAL = 104;
/** a taller window (a 16:10 tablet) shares its extra height between bigger rows and a higher hand */
const TALL_EXTRA_FRONT = 0.12;
const TALL_EXTRA_BACK = 0.09;
const TALL_EXTRA_HAND = 0.4;
const TALL_MAX_HAND_RAISE = 110;
const CARD_RATIO = 88 / 63;
/** the stack's card between the battlefields: as big as fits, but still a card on the shortest phone */
const STACK_ASIDE_MIN = 100;
const STACK_ASIDE_MAX = 170;
/** it stands just under the opponent's creatures, clear of the frame and glow above yours */
const STACK_ASIDE_ABOVE = 6;
const STACK_ASIDE_BELOW = 28;
/**
 * A phone held upright shows the tall stage at a third of its size, where a finger's button (44 window pixels) is over
 * 120 stage pixels: beside your seat it would cover your piles, so the decision buttons get a row of their own. The
 * hand and the creatures give up some of their extra height for it.
 */
const PHONE_BUTTON = 90;
const PHONE_ROW_GAP = 20;
const PHONE_EXTRA_FRONT = 0.08;
const PHONE_MAX_HAND_RAISE = 60;
/** both bands of seats and piles: the command zone's label is on a second line, under its crown */
const PHONE_TOP_BAND = 235;
const PHONE_BOTTOM_BAND = 205;
/** the opponent's hidden hand, clear of the log and menu buttons */
const PHONE_HIDDEN_HAND_X = 470;
/** a hand card shows at least 31 of the 44 window pixels of a finger's button, about ten cards across; a bigger hand scrolls */
const PHONE_HAND_SPREAD = 31 / 44;
const PHONE_HAND_LEAN = 56;

const cache = new Map<string, MatchLayout>();

type StageSize = Pick<StageContextValue, 'layout' | 'width' | 'height'> & Partial<Pick<StageContextValue, 'scale'>>;

/**
 * The layout for a stage size. The same size gives the same objects (rows included), so memoized zones don't
 * re-render because the layout was worked out again.
 */
export function matchLayout(stage: StageSize, size: MatchSize = 'fit'): MatchLayout {
  const button = stage.layout === 'tall' ? Math.ceil(44 / (stage.scale ?? 1)) : 0;
  const actionRow = button > PHONE_BUTTON ? button + PHONE_ROW_GAP : 0;
  const key = `${stage.layout}:${stage.width}:${stage.height}:${size}:${actionRow}`;
  let layout = cache.get(key);
  if (!layout) {
    if (cache.size > 16) cache.clear();
    layout = computeLayout(stage, MATCH_SIZE_SCALE[size] ?? 1, actionRow);
    const columns = new Map<string, RowsPlacement>();
    const them = layout.them;
    layout.them = (index, count) => {
      const column = `${index}/${count}`;
      let place = columns.get(column);
      if (!place) {
        place = them(index, count);
        columns.set(column, place);
      }
      return place;
    };
    cache.set(key, layout);
  }
  return layout;
}

function computeLayout(stage: StageSize, sizeScale: number, actionRow: number): MatchLayout {
  // the tall layout has no room to spare: a bigger match size is for desktops and laptops
  if (stage.layout === 'tall') return tallLayout(stage.width, stage.height, actionRow);
  const fieldWidth = stage.width - FIELD_LEFT - FIELD_RIGHT_MARGIN;
  const extra = Math.max(0, stage.height - STAGE_HEIGHT);
  const half = Math.round(extra / 2);
  const fitFront = Math.round(150 + extra * WIDE_EXTRA_FRONT);
  const frontIdeal = Math.min(Math.round(fitFront * sizeScale), fitFront + WIDE_MAX_FRONT_GROWTH);
  const backIdeal = Math.round(112 + extra * WIDE_EXTRA_BACK);
  const frontGrowth = Math.round((fitFront - 150) * CARD_RATIO);
  const backGrowth = Math.round((backIdeal - 112) * CARD_RATIO);
  // a bigger match size grows each creature row by `grow`, paid for with the room above the opponent's lands: their
  // rows rise by both rows' growth, the seam by one, and your lands stay where they are
  const grow = Math.round((frontIdeal - fitFront) * CARD_RATIO);
  const lift = 2 * grow;
  return {
    tall: false,
    fieldLeft: FIELD_LEFT,
    fieldWidth,
    me: { left: FIELD_LEFT, width: fieldWidth, frontTop: 556 + half - lift + grow, backTop: 778 + half + frontGrowth - lift + 2 * grow, frontIdeal, backIdeal },
    them: (index, count) => {
      const width = fieldWidth / count;
      return {
        left: FIELD_LEFT + index * width,
        width: width - (count > 1 ? 24 : 0),
        frontTop: (count === 1 ? 330 : 324) + backGrowth - lift,
        backTop: 160 - lift,
        frontIdeal,
        backIdeal,
      };
    },
    seam: STAGE_HEIGHT / 2 + half - lift + grow,
    playLine: stage.height - 300,
    myPlate: { left: WIDE_SEAT_MARGIN, bottom: WIDE_SEAT_MARGIN },
    myPiles: { left: 24, top: 600 + half },
    theirPlate: (index, count) => ({ left: 24, top: count === 1 ? 24 : 16 + index * SEAT_SPACING }),
    theirPiles: { left: 24, top: 140 },
    hiddenHandX: (index, count) => FIELD_LEFT + (index + 0.5) * (fieldWidth / count),
    stackPoint: { x: stage.width - 341, y: 470 + half },
    stackAside: null,
    actionRow: 0,
    handRaise: 0,
    handClearRight: WIDE_CORNER,
    handMinSpread: HAND_MIN_SPREAD,
    handLean: 0,
    handCard: Math.round(HAND_CARD_WIDTH * sizeScale),
  };
}

function tallLayout(width: number, height: number, actionRow: number): MatchLayout {
  const phone = actionRow > 0;
  const fieldLeft = TALL_MARGIN;
  const fieldWidth = width - 2 * TALL_MARGIN;
  const extra = Math.max(0, height - MIN_TALL_HEIGHT);
  const frontIdeal = Math.round(TALL_FRONT_IDEAL + extra * (phone ? PHONE_EXTRA_FRONT : TALL_EXTRA_FRONT));
  const backIdeal = Math.round(TALL_BACK_IDEAL + extra * TALL_EXTRA_BACK);
  const handRaise = Math.round(Math.min(phone ? PHONE_MAX_HAND_RAISE : TALL_MAX_HAND_RAISE, extra * TALL_EXTRA_HAND));
  const frontHeight = frontIdeal * CARD_RATIO;
  const backHeight = backIdeal * CARD_RATIO;
  const bandTop = height - TALL_HAND - handRaise - actionRow - (phone ? PHONE_BOTTOM_BAND : TALL_BOTTOM_BAND);
  const myBack = bandTop - TALL_ROW_GAP - backHeight;
  const myFront = myBack - TALL_ROW_GAP - frontHeight;
  const theirBack = phone ? PHONE_TOP_BAND : TALL_TOP_BAND;
  const theirFront = theirBack + backHeight + TALL_ROW_GAP;
  const seam = Math.round((theirFront + frontHeight + myFront) / 2);
  const gap = myFront - theirFront - frontHeight;
  const asideWidth = Math.round(Math.max(STACK_ASIDE_MIN, Math.min(STACK_ASIDE_MAX, (gap - STACK_ASIDE_ABOVE - STACK_ASIDE_BELOW) / CARD_RATIO)));
  const asideTop = Math.min(theirFront + frontHeight + STACK_ASIDE_ABOVE, seam - (asideWidth * CARD_RATIO) / 2);
  const column = (index: number, count: number) => fieldWidth / count * index;
  return {
    tall: true,
    fieldLeft,
    fieldWidth,
    me: { left: fieldLeft, width: fieldWidth, frontTop: myFront, backTop: myBack, frontIdeal, backIdeal },
    them: (index, count) => ({
      left: fieldLeft + column(index, count),
      width: fieldWidth / count - (count > 1 ? 16 : 0),
      frontTop: theirFront,
      backTop: theirBack,
      frontIdeal,
      backIdeal,
    }),
    seam,
    playLine: bandTop,
    myPlate: { left: TALL_MARGIN, top: bandTop + 20 },
    myPiles: { left: 290, top: bandTop + 8 },
    theirPlate: (index, count) => ({ left: fieldLeft + column(index, count), top: count === 1 ? 24 : 16 }),
    theirPiles: { left: 290, top: 52 },
    hiddenHandX: (index, count) => (count === 1 ? (phone ? PHONE_HIDDEN_HAND_X : width - 330) : fieldLeft + column(index + 1, count) - 120),
    stackPoint: { x: TALL_MARGIN + 95, y: seam - 180 },
    stackAside: { top: Math.round(asideTop), width: asideWidth },
    actionRow,
    handRaise,
    handClearRight: 0,
    handMinSpread: phone ? Math.round((actionRow - PHONE_ROW_GAP) * PHONE_HAND_SPREAD) : HAND_MIN_SPREAD,
    handLean: phone ? PHONE_HAND_LEAN : 0,
    handCard: HAND_CARD_WIDTH,
  };
}
