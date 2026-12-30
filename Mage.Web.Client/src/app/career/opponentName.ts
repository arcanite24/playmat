const INTERNAL_OPPONENT_ID = /^(?:bot-[a-z0-9-]+|(?:standard|pioneer|modern|commander|pauper|brawl|legacy|limited)-[a-z0-9-]+|[a-z0-9]+(?:-[a-z0-9]+)+-s\d+)$/i;

/** True for run keys ("limited:<id>") or raw ladder bot slugs ("commander-signature-s5") that should never be printed. */
export function isInternalOpponentId(value: string | undefined): boolean {
  if (!value) return false;
  return value.includes(':') || INTERNAL_OPPONENT_ID.test(value.trim());
}

/** Formats a ranked/league opponent with their deck name when both are distinct. */
export function formatLadderOpponent(opponent: { name?: string; deckName?: string } | null | undefined): string {
  const name = opponent?.name?.trim() ?? '';
  const deckName = opponent?.deckName?.trim() ?? '';
  if (name && deckName && name.toLowerCase() !== deckName.toLowerCase()) {
    return `${name} (${deckName})`;
  }
  return name || deckName;
}

/**
 * The name to put in "Victory against …": the face we found, or the result's opponent when it's a name. Mode run keys
 * ("limited:<run id>") and raw ladder bot slugs ("commander-signature-s5") are never printed (#145).
 */
export function opponentName(found: string | undefined, opponent: string | undefined): string | null {
  if (found) return found;
  return opponent && !isInternalOpponentId(opponent) ? opponent : null;
}
