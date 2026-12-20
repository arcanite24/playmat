//! Leaf-Crowned Elder: "Kinship - At the beginning of your upkeep, you may look at the top card of your library. If
//! it shares a creature type with Leaf-Crowned Elder, you may reveal it. If you do, you may play that card without
//! paying its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LeafCrownedElder.LeafCrownedElderPlayEffect", apply)];

/// Optionally plays the revealed card (land or spell) without paying its mana cost.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else { return Some(()) };
    let name = game.obj(card).def.name.clone();
    if choose_use(game, d, you, &format!("Play {name} without paying its mana cost?"))? {
        if game.obj(card).is(CardType::Land) {
            if game.active == Some(you) && game.player(you).lands_played < lands_per_turn(game, you) {
                enter_battlefield(game, d, card, you, false);
                game.player_mut(you).lands_played += 1;
                note(game, EventKind::Land, Some(you), Some(card), None, 0);
            }
        } else {
            cast_free(game, d, you, card);
        }
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
