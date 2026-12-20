//! Transforming Flourish: "Destroy target artifact or creature you don't control. If that permanent is destroyed this
//! way, its controller exiles cards from the top of their library until they exile a nonland card, then they may cast
//! that card without paying its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TransformingFlourish.TransformingFlourishEffect", apply)];

/// Destroys the targeted artifact or creature; if destroyed this way, its controller exiles from the top of their
/// library until a nonland card is exiled and may cast it without paying its mana cost.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let controller = game.obj(target).controller;
    let zcc = game.obj(target).zcc;
    destroy(game, target);
    let destroyed = game.obj(target).zone != Zone::Battlefield || game.obj(target).zcc != zcc;
    if !destroyed || game.player(controller).lost {
        return Some(());
    }
    let library: Vec<ObjId> = game.player(controller).library.clone();
    for card in library {
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone == Zone::Exile && !game.has_type(card, CardType::Land) {
            let msg = format!("Cast {} without paying its mana cost?", log::object(game, card));
            if choose_use(game, d, controller, &msg)? {
                cast_allowed_with(game, d, controller, card, true);
                if d.stopped() {
                    return None;
                }
            }
            break;
        }
    }
    Some(())
}
