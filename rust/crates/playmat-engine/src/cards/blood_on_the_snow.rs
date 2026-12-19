//! Blood on the Snow: "Choose one - Destroy all creatures. / Destroy all planeswalkers. Then return a creature or
//! planeswalker card with mana value X or less from your graveyard to the battlefield, where X is the amount of {S}
//! spent to cast this spell."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BloodOnTheSnow.BloodOnTheSnowEffect", apply)];

/// Choose a creature or planeswalker card with mana value at most the amount of snow mana spent to cast this spell
/// from your graveyard (not targeted) and return it to the battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let snow = game.obj(cx.source_id()).snow_spent;
    let can: Vec<ObjId> = game
        .player(you)
        .graveyard
        .iter()
        .copied()
        .filter(|&c| {
            let o = game.obj(c);
            (o.is(CardType::Creature) || o.is(CardType::Planeswalker)) && o.def.mana_value() <= snow
        })
        .collect();
    if can.is_empty() {
        return Some(());
    }
    let message = format!("a creature or planeswalker card with mana value {snow} or less from your graveyard");
    let Some(&card) = choose_cards(game, d, you, &can, &can, 1, 1, &message)?.first() else {
        return Some(());
    };
    put_onto_battlefield(game, d, card, you);
    if d.stopped() {
        return None;
    }
    Some(())
}
