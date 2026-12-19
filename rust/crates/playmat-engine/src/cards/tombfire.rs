//! Tombfire: "Target player exiles all cards with flashback from their graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Tombfire.TombfireEffect", apply)];

/// Exiles every card with flashback from the targeted player's graveyard.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.player(0) else {
        return Some(());
    };
    let you = cx.controller();
    let src = cx.source_id();
    let filter = Filter::of(vec![Pred::AbilityClass { class: "FlashbackAbility".into() }]);
    let cards: Vec<ObjId> = game
        .player(target)
        .graveyard
        .iter()
        .copied()
        .filter(|&c| game.filter_matches(&filter, you, Some(src), c))
        .collect();
    for card in cards {
        if game.obj(card).zone == Zone::Graveyard {
            game.move_to(card, Zone::Exile);
        }
    }
    Some(())
}
