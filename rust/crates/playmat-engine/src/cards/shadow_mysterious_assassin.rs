//! Shadow, Mysterious Assassin: "Deathtouch. Throw -- Whenever Shadow deals combat damage to a player, you may
//! sacrifice another nonland permanent. If you do, draw two cards and each opponent loses life equal to the mana value
//! of the sacrificed permanent."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ShadowMysteriousAssassin.ShadowMysteriousAssassinEffect", apply)];

/// Optionally sacrifices another nonland permanent you control; if sacrificed, draws two cards and each opponent
/// loses life equal to its mana value.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let possible: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|o| *o != src && game.obj(*o).controller == you && !game.has_type(*o, CardType::Land))
        .collect();
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &possible, &possible, 0, 1, &rule)?;
    let Some(perm) = chosen.first().copied() else {
        return Some(());
    };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = game.obj(perm).zcc;
    let mv = game.obj(perm).def.mana_value() as i32;
    sacrifice(game, perm);
    let after = game.obj(perm);
    if after.zone == Zone::Battlefield && after.zcc == zcc {
        return Some(());
    }
    draw(game, you, 2);
    if mv < 1 {
        return Some(());
    }
    for i in 0..game.players.len() {
        let seat = i;
        if seat != you && !game.player(seat).lost {
            lose_life_by(game, seat, mv, Some(src), false);
        }
    }
    Some(())
}
