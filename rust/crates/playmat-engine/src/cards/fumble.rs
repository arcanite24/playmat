//! Fumble: "Return target creature to its owner's hand. Gain control of all Auras and Equipment that
//! were attached to it, then attach them to another creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Fumble.FumbleEffect", apply)];

fn aura_can_attach(game: &Game, att: ObjId, target: ObjId, controller: Seat) -> bool {
    if !game.has_subtype(att, "Aura") {
        return true;
    }
    match game.obj(att).def.spell.targets.first() {
        Some(crate::card::TargetDef::TargetPermanent { filter, .. }) => {
            game.filter_matches(filter, controller, Some(att), target)
        }
        _ => false,
    }
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let you = cx.controller();
    let attachments: Vec<ObjId> = game
        .attachments(target)
        .filter(|a| game.has_subtype(*a, "Aura") || game.has_subtype(*a, "Equipment"))
        .collect();
    game.move_to(target, Zone::Hand);
    if attachments.is_empty() {
        return Some(());
    }
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|o| game.has_type(*o, CardType::Creature) && !game.obj(*o).phased_out)
        .collect();
    let new_creature = if !creatures.is_empty() {
        let rule = item_rule(game, cx.item);
        choose_cards(game, d, you, &creatures, &creatures, 1, 1, &rule)?.first().copied()
    } else {
        None
    };
    for att in attachments {
        if game.obj(att).zone != Zone::Battlefield {
            continue;
        }
        if !game.has_subtype(att, "Aura") && !game.has_subtype(att, "Equipment") {
            continue;
        }
        let before = game.obj(att).controller;
        let zcc = game.obj(att).zcc;
        game.control_changes.push(crate::state::ControlChange {
            target: att,
            zcc,
            to: you,
            before,
            until: crate::state::ControlUntil::Forever,
        });
        if before != you {
            set_controller(game, att, you);
        }
        if let Some(new_c) = new_creature {
            if game.obj(new_c).zone == Zone::Battlefield
                && !game.protected_from(new_c, att)
                && aura_can_attach(game, att, new_c, you)
            {
                let new_zcc = game.obj(new_c).zcc;
                game.attach_to(att, new_c, new_zcc);
            }
        }
    }
    refresh_control(game);
    refresh_becomes(game);
    Some(())
}
