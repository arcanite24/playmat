//! Blue Mage's Cane: "... Whenever this creature attacks, exile up to one target instant or sorcery card from defending
//! player's graveyard. If you do, copy it. You may cast the copy by paying {3} rather than paying its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BlueMagesCane.BlueMagesCaneEffect", apply)];

/// Exiles the targeted instant or sorcery card from a graveyard, copies it in exile, and lets its controller cast the
/// copy by paying {3} instead of its mana cost.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let controller = cx.controller();
    game.move_to(card, Zone::Exile);
    let def = game.obj(card).def.clone();
    let copy = game.create_obj(def, controller, Zone::Exile);
    game.obj_mut(copy).token = true;
    Arc::make_mut(&mut game.exile).push(copy);
    let name = game.obj(copy).def.name.clone();
    let message = format!("Cast {name} by paying {{3}}?");
    if !choose_use(game, d, controller, &message)? {
        return Some(());
    }
    game.obj_mut(copy).play_cost = ManaCost::parse("{3}").ok();
    cast_allowed(game, d, controller, copy);
    if d.stopped() {
        return None;
    }
    Some(())
}
