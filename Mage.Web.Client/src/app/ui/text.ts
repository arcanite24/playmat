/**
 * Server text without internal object ids ("Ajani's Aid [cf6]"), for plain-text places like headings. Spaces the
 * server leaves before punctuation ("Pay Kicker {4} ?") go too. Pass `trim = false` when preserving leading/trailing
 * spaces between inline segments (e.g. game log lines).
 */
export function cleanText(text: string, trim = true): string {
  const cleaned = text.replace(/\s*\[[0-9a-f]{3,}\]/gi, '').replace(/\s+([?!,;:]|\.(?!\d))/g, '$1').replace(/\s{2,}/g, ' ');
  return trim ? cleaned.trim() : cleaned;
}
