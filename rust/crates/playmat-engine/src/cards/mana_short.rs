//! Mana Short: "Tap all lands target player controls and that player loses all unspent mana."

use super::*;
use crate::card::Mana;

pub const HANDLERS: &[Handler] = &[Handler::effect("ManaShort.ManaShortEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.player(0) else { return Some(()) };
    let lands: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.obj(o).controller == target && game.has_type(o, CardType::Land))
        .collect();
    for l in lands {
        tap(game, l);
    }
    game.player_mut(target).mana_pool = Mana::default();
    Some(())
}
