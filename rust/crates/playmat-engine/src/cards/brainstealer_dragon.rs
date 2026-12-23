//! Brainstealer Dragon: "Flying. At the beginning of your end step, exile the top card of each opponent's library.
//! You may play those cards for as long as they remain exiled. If you cast a spell this way, you may spend mana as
//! though it were mana of any color to cast it. Whenever a nonland permanent an opponent owns you control enters,
//! they lose life equal to its mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("BrainstealerDragon.BrainstealerDragonExileEffect", apply),
    Handler::effect("BrainstealerDragon.BrainstealerDragonLifeEffect", life_effect),
];

/// Exiles the top card of each opponent's library and allows the controller to play them for as long as they remain
/// exiled, spending mana as though it were mana of any color to cast them.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let opponents = game.opponents_of(you);
    let mut top_cards = Vec::new();
    for opp in opponents {
        if let Some(&c) = game.player(opp).library.first() {
            top_cards.push(c);
        }
    }
    for c in top_cards {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            let o = game.obj_mut(c);
            o.may_play = Some((you, u32::MAX));
            o.may_play_end_step = false;
            o.may_play_while = None;
            o.any_mana = true;
            o.cast_only = false;
        }
    }
    Some(())
}

/// Causes the owner of the entering nonland permanent to lose life equal to its mana value.
fn life_effect(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else {
        return Some(());
    };
    let owner = game.obj(perm).owner;
    let mv = game.obj(perm).def.mana_value() as i32;
    if mv > 0 {
        lose_life(game, owner, mv);
    }
    Some(())
}
