//! Ascend from Avernus: "Return all creature and planeswalker cards with mana value X or less from your graveyard to
//! the battlefield. Exile Ascend from Avernus."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AscendFromAvernus.AscendFromAvernusEffect", apply)];

/// Returns all creature and planeswalker cards in the controller's graveyard with mana value X or less to the
/// battlefield
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let max_mv = cx.item.x.max(0) as u32;
    let cards: Vec<ObjId> = game
        .player(you)
        .graveyard
        .iter()
        .copied()
        .filter(|&c| {
            let obj = game.obj(c);
            (obj.is(CardType::Creature) || obj.is(CardType::Planeswalker)) && obj.def.mana_value() <= max_mv
        })
        .collect();
    for c in cards {
        if game.obj(c).zone == Zone::Graveyard {
            enter_battlefield(game, d, c, you, false);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
