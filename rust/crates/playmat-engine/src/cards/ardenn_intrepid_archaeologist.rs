//! Ardenn, Intrepid Archaeologist: "At the beginning of combat on your turn, you may attach any number of Auras and
//! Equipment you control to target permanent or player."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("ArdennIntrepidArchaeologist.ArdennIntrepidArchaeologistEffect", apply)];

fn can_attach_to_player(game: &Game, att: ObjId, seat: Seat) -> bool {
    if !game.has_subtype(att, "Aura") || game.has_type(att, CardType::Creature) {
        return false;
    }
    let att_controller = game.obj(att).controller;
    match game.obj(att).def.spell.targets.first() {
        Some(TargetDef::TargetPlayer { .. } | TargetDef::TargetPlayerOrPlaneswalker) => true,
        Some(TargetDef::TargetOpponent | TargetDef::TargetOpponentOrPlaneswalker) => seat != att_controller,
        Some(TargetDef::TargetPermanentOrPlayer { opponents, .. }) => !*opponents || seat != att_controller,
        _ => false,
    }
}

fn can_attach_to_permanent(game: &Game, att: ObjId, to: ObjId) -> bool {
    if att == to || game.has_type(att, CardType::Creature) || game.protected_from(to, att) {
        return false;
    }
    let is_aura = game.has_subtype(att, "Aura");
    let is_equip = game.has_subtype(att, "Equipment");
    if is_equip && !game.has_type(to, CardType::Creature) {
        return false;
    }
    if is_aura {
        let att_controller = game.obj(att).controller;
        match game.obj(att).def.spell.targets.first() {
            Some(TargetDef::TargetPermanent { filter, .. })
            | Some(TargetDef::TargetPermanentOrPlayer { filter, .. }) => {
                if !game.filter_matches(filter, att_controller, Some(att), to) {
                    return false;
                }
            }
            Some(TargetDef::TargetPlayer { .. } | TargetDef::TargetOpponent) => return false,
            Some(TargetDef::TargetPlayerOrPlaneswalker | TargetDef::TargetOpponentOrPlaneswalker) => {
                if !game.has_type(to, CardType::Planeswalker) {
                    return false;
                }
            }
            Some(_) => {}
            None => {
                if game.obj(att).def.has_subtype("Role") && !game.has_type(to, CardType::Creature) {
                    return false;
                }
            }
        }
    }
    true
}

/// Controller chooses any number of Auras and Equipment they control and attaches each legal one to the target.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let Some(target) = cx.target(0) else {
        return Some(());
    };
    match target {
        Target::Obj(to) if game.obj(to).zone != Zone::Battlefield => return Some(()),
        Target::Player(p) if game.player(p).lost => return Some(()),
        _ => {}
    }
    let possible: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            o.controller == controller
                && !o.phased_out
                && (game.has_subtype(id, "Aura") || game.has_subtype(id, "Equipment"))
        })
        .collect();
    let chosen = if possible.is_empty() {
        let _ = ask(game, d, controller, &Query::Cards { objs: Vec::new(), required: false });
        if d.stopped() {
            return None;
        }
        Vec::new()
    } else {
        choose_cards_rounds(game, d, controller, &possible, 0, possible.len())?
    };
    for att in chosen {
        if game.obj(att).zone != Zone::Battlefield {
            continue;
        }
        match target {
            Target::Player(seat) => {
                if can_attach_to_player(game, att, seat) {
                    game.attach_to_player(att, seat);
                }
            }
            Target::Obj(to) => {
                if game.obj(to).zone == Zone::Battlefield && can_attach_to_permanent(game, att, to) {
                    let zcc = game.obj(to).zcc;
                    game.attach_to(att, to, zcc);
                }
            }
        }
    }
    Some(())
}
