//! Entrails Feaster: "At the beginning of your upkeep, you may exile a creature card from a graveyard. If you do, put
//! a +1/+1 counter on Entrails Feaster. If you don't, tap Entrails Feaster."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EntrailsFeaster.EntrailsFeasterEffect", apply)];

/// Lets the controller exile a creature card from any graveyard to put a +1/+1 counter on Entrails Feaster;
/// otherwise taps Entrails Feaster if it is still on the battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let candidates: Vec<ObjId> = (0..game.seats())
        .flat_map(|s| game.player(s).graveyard.iter().copied())
        .filter(|&c| game.has_type(c, CardType::Creature))
        .collect();
    if !candidates.is_empty() && choose_use(game, d, you, "Exile a creature card from a graveyard?")? {
        let rule = item_rule(game, cx.item);
        let chosen = choose_cards(game, d, you, &candidates, &candidates, 1, 1, &rule)?;
        if let Some(card) = chosen.first().copied() {
            game.move_to(card, Zone::Exile);
            if cx.source_on_battlefield(game) {
                add_counters_by(game, cx.source_id(), "+1/+1", 1, Some(you));
            }
            return Some(());
        }
    }
    if cx.source_on_battlefield(game) {
        tap(game, cx.source_id());
    }
    Some(())
}
