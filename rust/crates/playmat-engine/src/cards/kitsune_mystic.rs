//! Kitsune Mystic (Autumn-Tail, Kitsune Sage): "{1}: Attach target Aura attached to a creature to another creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KitsuneMystic.AutumnTailEffect", apply)];

/// Moves the targeted Aura attached to a creature onto another creature chosen by the controller.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(aura) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(aura).zone != Zone::Battlefield {
        return Some(());
    }
    let Some((attached, _)) = game.obj(aura).attached_to else {
        return Some(());
    };
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| p != attached && game.has_type(p, CardType::Creature) && !game.obj(p).phased_out)
        .collect();
    if creatures.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let Some(&target) = choose_cards(game, d, you, &creatures, &creatures, 1, 1, &rule)?.first() else {
        return Some(());
    };
    if game.obj(target).zone == Zone::Battlefield
        && game.obj(aura).zone == Zone::Battlefield
        && !game.protected_from(target, aura)
        && aura_can_attach(game, aura, target, game.obj(aura).controller)
    {
        let zcc = game.obj(target).zcc;
        game.attach_to(aura, target, zcc);
    }
    Some(())
}

/// Checks whether an Aura's enchant filter allows attaching to `target`.
fn aura_can_attach(game: &Game, aura: ObjId, target: ObjId, controller: Seat) -> bool {
    match game.obj(aura).def.spell.targets.first() {
        Some(TargetDef::TargetPermanent { filter, .. }) => {
            game.filter_matches(filter, controller, Some(aura), target)
        }
        _ => false,
    }
}
