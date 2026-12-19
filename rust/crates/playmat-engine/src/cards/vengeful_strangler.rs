//! Vengeful Strangler // Strangling Grasp:
//! Front: "Vengeful Strangler can't block. When Vengeful Strangler dies, return it to the battlefield transformed
//! under your control attached to target creature or planeswalker an opponent controls."
//! Back: "Enchant creature or planeswalker an opponent controls. At the beginning of your upkeep, enchanted
//! permanent's controller sacrifices a nonland permanent of their choice, then that player loses 1 life."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("VengefulStrangler.VengefulStranglerEffect", return_transformed),
    Handler::effect("VengefulStrangler.StranglingGraspEffect", upkeep_sac_and_lose_life),
];

/// Returns Vengeful Strangler from the graveyard transformed into Strangling Grasp under your control, attached to
/// the targeted creature or planeswalker an opponent controls. Checks protection and Enchant legality against the
/// back face before moving it.
fn return_transformed(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(attach_to) = cx.obj(0) else { return Some(()) };
    if game.obj(attach_to).zone != Zone::Battlefield {
        return Some(());
    }
    let attach_zcc = game.obj(attach_to).zcc;
    let (card, zcc) = cx.source;
    if game.obj(card).zone != Zone::Graveyard || game.obj(card).zcc != zcc {
        return Some(());
    }
    let Some(back) = game.obj(card).def.transform_back.clone() else { return Some(()) };
    let is_aura = back.has_subtype("Aura");
    let front = std::mem::replace(&mut game.obj_mut(card).def, back.clone());
    if is_aura {
        let valid_target = match back.spell.targets.first() {
            Some(TargetDef::TargetPermanent { filter, .. }) => game.filter_matches(filter, you, Some(card), attach_to),
            _ => false,
        };
        if !valid_target || game.protected_from(attach_to, card) {
            game.obj_mut(card).def = front;
            return Some(());
        }
    }
    // Temporarily clear `spell.targets` so `enter_battlefield` does not prompt to pick an Aura target;
    // the full back face is restored and attached directly to `attach_to` immediately after entering.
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
            if game.obj(attach_to).zone == Zone::Battlefield && game.obj(attach_to).zcc == attach_zcc {
                game.attach_to(card, attach_to, attach_zcc);
            }
        }
    } else if let Some(orig) = game.obj_mut(card).front.take() {
        game.obj_mut(card).def = orig;
    }
    Some(())
}

/// Enchanted permanent's controller (using LKI if Strangling Grasp or the permanent left the battlefield)
/// sacrifices a nonland permanent of their choice, then loses 1 life.
fn upkeep_sac_and_lose_life(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = game.obj(cx.source_id());
    let attached = if src.zone == Zone::Battlefield { src.attached_to } else { src.lki_attached_to };
    let Some((perm, _)) = attached else { return Some(()) };
    let player = game.obj(perm).controller;
    if game.player(player).lost {
        return Some(());
    }
    let candidates: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.obj(o).controller == player && !game.has_type(o, CardType::Land))
        .collect();
    if !candidates.is_empty() {
        let q = Query::Cards { objs: candidates.clone(), required: true };
        let chosen = loop {
            match ask(game, d, player, &q) {
                Answer::Obj(o) if candidates.contains(&o) => break o,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        };
        sacrifice(game, chosen);
    }
    lose_life_by(game, player, 1, Some(cx.source_id()), false);
    Some(())
}
