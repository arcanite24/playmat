//! `MillThenPutInHandEffect(amount, filter[, optional])`: handles the `DynamicValue` overloads not covered directly
//! by `transpile.py` (e.g. Barrowgoyf's `SavedDamageValue.MANY`).

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("MillThenPutInHandEffect", apply).args(&["amount", "filter", "bool"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let amount = cx.arg_amount(game, 0)?.max(0) as usize;
    let Some(filter) = cx.filters.first() else { return Some(()) };
    let optional = cx.args.get(2).map(|s| s.trim() == "true").unwrap_or(true);
    let milled: Vec<ObjId> = game.player(you).library.iter().take(amount).copied().collect();
    for &c in &milled {
        game.move_to(c, Zone::Graveyard);
    }
    if milled.is_empty() {
        return Some(());
    }
    let possible: Vec<ObjId> = milled
        .iter()
        .copied()
        .filter(|&c| game.filter_matches(filter, you, Some(cx.source_id()), c))
        .collect();
    let min = if optional || possible.is_empty() { 0 } else { 1 };
    let rule_text = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &milled, &possible, min, 1, &rule_text)?;
    for c in chosen {
        game.move_to(c, Zone::Hand);
    }
    Some(())
}
