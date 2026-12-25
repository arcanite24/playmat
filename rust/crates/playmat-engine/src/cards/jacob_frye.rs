//! Jacob Frye: "Partner with Evie Frye. Whenever one or more Assassins you control deal combat damage to a player,
//! exile up to one target Assassin card or card with freerunning from your graveyard. If you do, copy it. You may
//! cast the copy."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("JacobFrye.JacobFryeEffect", apply)];

/// Exiles the targeted card from the graveyard, creates a copy of it in exile, and offers to cast the copy paying
/// its costs (`CardUtil.castSingle(..., false)`).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let def = game.obj(card).lki_def.clone().unwrap_or_else(|| game.obj(card).def.clone());
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone != Zone::Exile {
        return Some(());
    }
    let copy = game.create_obj(def, you, Zone::Exile);
    Arc::make_mut(&mut game.exile).push(copy);
    let land = game.obj(copy).is(CardType::Land) && game.obj(copy).def.back.is_none();
    if land {
        return Some(());
    }
    // Match JacobFrye.java / CardUtil.castSingle: offer casting directly without a prior YesNo confirmation.
    // Leave uncast copies in exile (matching XMage's `GameState.copyCard`) instead of deleting them in SBA 704.5e.
    let cast = cast_allowed(game, d, you, copy);
    if d.stopped() {
        return None;
    }
    if cast {
        game.obj_mut(copy).token = true;
    }
    Some(())
}
