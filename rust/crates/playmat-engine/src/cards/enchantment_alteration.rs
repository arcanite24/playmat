//! Enchantment Alteration: "Attach target Aura attached to a creature or land to another permanent of that type."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("EnchantmentAlteration.EnchantmentAlterationEffect", apply),
    Handler::predicate("EnchantmentAlteration.SharesEnchantedCardTypePredicate", shares_enchanted_card_type),
];

fn shares_enchanted_card_type(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let Some(Target::Obj(aura)) = game.chosen_before.first().copied() else {
        return true;
    };
    let Some(host) = game.attached(aura) else {
        return false;
    };
    if host == id {
        return false;
    }
    (game.has_type(host, CardType::Creature) && game.has_type(id, CardType::Creature))
        || (game.has_type(host, CardType::Land) && game.has_type(id, CardType::Land))
}

/// Moves the targeted Aura from its current host to the second targeted permanent if it is a legal target for the
/// Aura.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let (Some(aura), Some(new_target)) = (cx.obj(0), cx.obj(1)) else { return Some(()) };
    if game.obj(aura).zone != Zone::Battlefield || game.obj(new_target).zone != Zone::Battlefield {
        return Some(());
    }
    let Some(old) = game.attached(aura) else { return Some(()) };
    if old == new_target {
        return Some(());
    }
    let aura_controller = game.obj(aura).controller;
    let legal = match game.obj(aura).def.spell.targets.first() {
        Some(TargetDef::TargetPermanent { filter, .. }) => {
            game.filter_matches(filter, aura_controller, Some(aura), new_target)
        }
        _ => false,
    };
    if legal && !game.protected_from(new_target, aura) {
        let new_zcc = game.obj(new_target).zcc;
        game.attach_to(aura, new_target, new_zcc);
    }
    Some(())
}
