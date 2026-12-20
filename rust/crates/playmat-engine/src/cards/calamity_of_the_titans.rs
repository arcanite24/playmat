//! Calamity of the Titans: "As an additional cost to cast this spell, reveal a colorless creature card from your hand.
//! Exile each creature and planeswalker with mana value less than the revealed card's mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CalamityOfTheTitans.CalamityOfTheTitansEffect", apply)];

/// Exiles every creature and planeswalker on the battlefield with mana value strictly less than the card revealed as
/// the additional cost.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(&revealed) = cx.item.cost_revealed.first() else { return Some(()) };
    let mv = game.obj(revealed).def.mana_value() as i32;
    let to_exile: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|p| {
            (game.has_type(*p, CardType::Creature) || game.has_type(*p, CardType::Planeswalker))
                && (game.obj(*p).def.mana_value() as i32) < mv
        })
        .collect();
    for p in to_exile {
        if game.obj(p).zone == Zone::Battlefield {
            game.move_to(p, Zone::Exile);
        }
    }
    Some(())
}
