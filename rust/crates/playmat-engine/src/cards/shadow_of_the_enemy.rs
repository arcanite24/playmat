//! Shadow of the Enemy: "Exile all creature cards from target player's graveyard. You may cast spells from among those
//! cards for as long as they remain exiled, and mana of any type can be spent to cast them."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ShadowOfTheEnemy.ShadowOfTheEnemyEffect", apply)];

/// Exiles all creature cards from the targeted player's graveyard and allows the controller to cast them for as long
/// as they remain exiled, spending mana as though it were mana of any type.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let cards: Vec<ObjId> = game
        .player(target_player)
        .graveyard
        .iter()
        .copied()
        .filter(|&c| game.has_type(c, CardType::Creature))
        .collect();
    if cards.is_empty() {
        return Some(());
    }
    let (src, zcc) = cx.source;
    for c in cards {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            let o = game.obj_mut(c);
            o.exiled_with = Some((src, zcc));
            o.may_play = Some((you, u32::MAX));
            o.any_mana = true;
        }
    }
    Some(())
}
