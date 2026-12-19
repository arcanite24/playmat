//! Ice Cave: "Whenever a player casts a spell, any other player may pay that spell's mana cost. If a player does,
//! counter the spell. (Mana cost includes color.)"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("IceCave.IceCaveEffect", apply)];

/// Players still in the game, from `you` in turn order (`getPlayersInRange`).
fn in_range(game: &Game, you: Seat) -> Vec<Seat> {
    let n = game.seats();
    (0..n).map(|i| (you + i) % n).filter(|p| !game.player(*p).lost).collect()
}

/// Gives each player other than the spell's controller a chance to pay that spell's mana cost to counter it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else { return Some(()) };
    if game.obj(spell).zone != Zone::Stack {
        return Some(());
    }
    let Some(spell_controller) =
        game.stack.iter().find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none()).map(|i| i.controller)
    else {
        return Some(());
    };
    let cost = game.obj(spell).def.cost.clone();
    let spell_name = game.obj(spell).name().to_string();
    for p in in_range(game, cx.controller()) {
        if p == spell_controller {
            continue;
        }
        let msg = format!("Pay {} to counter {}?", cost.text, spell_name);
        if !choose_use(game, d, p, &msg)? {
            continue;
        }
        let paid = pay_mana(game, d, p, &cost);
        if d.stopped() {
            return None;
        }
        if paid {
            if log::kept(game) {
                log::inform(game, format!("{} pays{} to counter {}.", log::player(p), cost.text, spell_name));
            }
            if game.obj(spell).zone == Zone::Stack && !cant_be_countered(game, spell) {
                note_countered(game, spell, cx.source_id(), cx.controller());
                Arc::make_mut(&mut game.stack).retain(|i| i.card != spell || i.ability.is_some() || i.delayed.is_some());
                game.move_to(spell, Zone::Graveyard);
            }
            break;
        }
    }
    Some(())
}
