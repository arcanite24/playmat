//! Radiant Grace // Radiant Restraints:
//! Front: "Enchant creature. Enchanted creature gets +1/+0 and has vigilance. When enchanted creature dies, return
//! Radiant Grace to the battlefield transformed under your control attached to target opponent."
//! Back: "Enchant player. Creatures enchanted player controls enter the battlefield tapped."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RadiantGrace.RadiantGraceEffect", return_transformed)];

/// Returns Radiant Grace from the graveyard to the battlefield transformed into Radiant Restraints under your control,
/// attached to the targeted opponent. Allows `zcc + 1` because `DiesAttachedTriggeredAbility` moves the Aura to
/// the graveyard during state-based actions before the trigger resolves.
fn return_transformed(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(attach_to) = cx.player(0) else { return Some(()) };
    let (card, zcc) = cx.source;
    if game.obj(card).zone != Zone::Graveyard || (game.obj(card).zcc != zcc && game.obj(card).zcc != zcc + 1) {
        return Some(());
    }
    let Some(back) = game.obj(card).def.transform_back.clone() else { return Some(()) };
    let is_aura = back.has_subtype("Aura");
    let front = std::mem::replace(&mut game.obj_mut(card).def, back.clone());
    if is_aura && (game.player_protected_from(attach_to, card) || back.spell.targets.is_empty()) {
        game.obj_mut(card).def = front;
        return Some(());
    }
    // Temporarily clear `spell.targets` so `enter_battlefield` does not prompt to choose an Aura target;
    // the full back face is restored and attached to `attach_to` immediately after entering.
    if is_aura {
        let mut entering_back = (*back).clone();
        entering_back.spell.targets.clear();
        game.obj_mut(card).def = Arc::new(entering_back);
    }
    game.obj_mut(card).front = Some(front);
    enter_battlefield(game, d, card, you, false);
    if d.stopped() {
        return None;
    }
    if game.obj(card).zone == Zone::Battlefield {
        if is_aura {
            game.obj_mut(card).def = back;
            game.attach_to_player(card, attach_to);
        }
    } else if let Some(orig) = game.obj_mut(card).front.take() {
        game.obj_mut(card).def = orig;
    }
    Some(())
}
