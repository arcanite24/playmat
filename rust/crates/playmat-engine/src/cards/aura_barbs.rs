//! Aura Barbs: "Each enchantment deals 2 damage to its controller, then each Aura attached to a creature deals 2
//! damage to the creature it's attached to."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AuraBarbs.AuraBarbsEffect", apply)];

/// First each active enchantment deals 2 damage to its controller, then each active Aura attached to a creature deals
/// 2 damage to that creature.
fn apply(game: &mut Game, _d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    let enchantments: Vec<(ObjId, Seat)> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| !game.obj(o).phased_out && game.has_type(o, CardType::Enchantment))
        .map(|o| (o, game.obj(o).controller))
        .collect();
    for (perm, controller) in enchantments {
        if !game.player(controller).lost {
            deal_damage(game, perm, Target::Player(controller), 2, false);
            if log::kept(game) {
                let msg = format!("2 damage assigned to {} from {}", log::player(controller), game.obj(perm).name());
                log::inform(game, msg);
            }
        }
    }

    let auras: Vec<(ObjId, ObjId)> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| {
            !game.obj(o).phased_out && game.has_type(o, CardType::Enchantment) && game.has_subtype(o, "Aura")
        })
        .filter_map(|o| {
            let to = game.attached(o)?;
            game.has_type(to, CardType::Creature).then_some((o, to))
        })
        .collect();
    for (aura, creature) in auras {
        deal_damage(game, aura, Target::Obj(creature), 2, false);
        if log::kept(game) {
            let msg = format!("2 damage assigned to {} from {}", game.obj(creature).name(), game.obj(aura).name());
            log::inform(game, msg);
        }
    }
    Some(())
}
