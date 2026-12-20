//! Grey Host Reinforcements: "Flying. Ward {3}. When Grey Host Reinforcements enters the battlefield, exile target
//! player's graveyard. Put a number of +1/+1 counters on Grey Host Reinforcements equal to the number of creature cards
//! exiled this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GreyHostReinforcements.GreyHostReinforcementsEffect", apply)];

/// Exiles all cards in target player's graveyard and adds that many creature-card +1/+1 counters to the source.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let grave: Vec<ObjId> = game.player(target_player).graveyard.clone();
    let total_creatures = grave.iter().filter(|&&c| game.has_type(c, CardType::Creature)).count() as i32;
    for card in grave {
        if game.obj(card).zone == Zone::Graveyard {
            game.move_to(card, Zone::Exile);
        }
    }
    if total_creatures > 0 && cx.source_on_battlefield(game) {
        add_counters_by(game, cx.source_id(), "+1/+1", total_creatures, Some(you));
    }
    Some(())
}
