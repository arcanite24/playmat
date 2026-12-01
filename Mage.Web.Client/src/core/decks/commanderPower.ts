import type { BracketGroupInfo, BracketInfo, DeckValidationResult } from '../../protocol/generated/views';
import { stripMarkup } from '../game/prompt';

export interface CommanderPowerSummary {
  /** lowest Commander bracket (1..5) the deck qualifies for, if brackets were returned */
  bracket: number | null;
  /** non-empty bracket categories (Game Changers, Extra Turns, Mass Land Destruction, Combos, etc.) */
  groups: { name: string; count: number; max: number | null; cards: string[] }[];
  /** XMage EDH power level score (null when the format validator does not compute one) */
  powerLevel: number | null;
  /** plain-text per-card power level breakdown lines */
  powerDetails: string[];
}

const BRACKET_UNLIMITED = 99;

/** Summarizes XMage's Commander bracket and EDH power level analysis from a deck validation reply. */
export function summarizeCommanderPower(
  validation: DeckValidationResult | null | undefined,
  isCommanderFormat: boolean,
): CommanderPowerSummary | null {
  if (!validation || !isCommanderFormat) return null;
  const brackets: BracketInfo[] = [...(validation.commanderBrackets ?? [])].sort((a, b) => (a.level ?? 0) - (b.level ?? 0));
  const lowestValid = brackets.find((entry) => entry.valid);
  const chosen = lowestValid ?? brackets[brackets.length - 1] ?? null;
  const bracket = chosen?.level ?? null;
  const groups = (chosen?.groups ?? [])
    .filter((group): group is BracketGroupInfo => (group.count ?? group.cards?.length ?? 0) > 0)
    .map((group) => ({
      name: group.name ?? 'Other',
      count: group.count ?? group.cards?.length ?? 0,
      max: group.max !== undefined && group.max < BRACKET_UNLIMITED ? group.max : null,
      cards: group.cards ?? [],
    }));
  const powerDetails = (validation.edhPowerDetails ?? []).map((line) => stripMarkup(line)).filter(Boolean);
  const hasPower = typeof validation.edhPowerLevel === 'number' && (validation.edhPowerLevel > 0 || powerDetails.length > 0 || brackets.length > 0);
  const powerLevel = hasPower ? (validation.edhPowerLevel ?? 0) : null;
  if (bracket === null && powerLevel === null) return null;
  return { bracket, groups, powerLevel, powerDetails };
}
