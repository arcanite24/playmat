//! Crown of Convergence: "Play with the top card of your library revealed. As long as the top card of your library
//! is a creature card, creatures you control that share a color with that card get +1/+1. {G}{W}: Put the top card
//! of your library on the bottom of your library."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::continuous(
        "CrownOfConvergence.CrownOfConvergenceColorBoostEffect",
        affects,
        Layer::ModifyPt(plus_one_one),
    ),
    Handler::effect("CrownOfConvergence.CrownOfConvergenceEffect", top_to_bottom),
];

fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    if o.zone != Zone::Battlefield || o.controller != cx.controller || !game.has_type(id, CardType::Creature) {
        return false;
    }
    let Some(&top) = game.player(cx.controller).library.first() else {
        return false;
    };
    let top_colors = game.colors(top);
    if top_colors.is_empty() {
        return false;
    }
    let perm_colors = game.colors(id);
    !perm_colors.is_empty() && perm_colors.iter().any(|c| top_colors.contains(c))
}

fn plus_one_one(_game: &Game, _cx: &StaticCx, _id: ObjId) -> (i32, i32) {
    (1, 1)
}

fn top_to_bottom(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let lib = &mut game.player_mut(you).library;
    if !lib.is_empty() {
        let top = lib.remove(0);
        lib.push(top);
    }
    Some(())
}
