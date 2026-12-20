//! Wondrous Crucible: "Permanents you control have ward {2}. At the beginning of your end step, mill two cards, then
//! exile a nonland card at random from your graveyard. Copy it. You may cast the copy without paying its mana cost."

use super::*;
use crate::card::Amount;

pub const HANDLERS: &[Handler] = &[Handler::effect("WondrousCrucible.WondrousCrucibleEffect", apply)];

/// Mills two cards, exiles a nonland card at random from the controller's graveyard, copies it in exile, and lets the
/// controller cast the copy without paying its mana cost.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    cx.run(game, d, &[EffectDef::MillCardsControllerEffect { amount: Amount::Fixed(2) }]);
    if d.stopped() {
        return None;
    }
    let nonlands: Vec<ObjId> = game
        .player(you)
        .graveyard
        .iter()
        .copied()
        .filter(|&c| !game.has_type(c, CardType::Land))
        .collect();
    if nonlands.is_empty() {
        return Some(());
    }
    let idx = if nonlands.len() > 1 {
        game.rng.next_int_bound(nonlands.len() as i32) as usize
    } else {
        0
    };
    let card = nonlands[idx];
    game.move_to(card, Zone::Exile);
    let def = game.obj(card).def.clone();
    let name = game.obj(card).name().to_string();
    let copy = game.create_obj(def, you, Zone::Exile);
    Arc::make_mut(&mut game.exile).push(copy);
    game.obj_mut(copy).token = true;
    let msg = format!("Cast copy of {name} without paying its mana cost?");
    if choose_use(game, d, you, &msg)? {
        cast_free_face(game, d, you, copy);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
