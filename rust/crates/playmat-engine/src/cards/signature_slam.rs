//! Signature Slam: "Put a +1/+1 counter on target creature you control, then each modified creature you control
//! deals damage equal to its power to target creature you don't control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SignatureSlam.SignatureSlamEffect", apply)];

fn is_modified(game: &Game, id: ObjId) -> bool {
    let o = game.obj(id);
    o.counters.iter().any(|(_, n)| *n > 0)
        || game.attachments(id).any(|a| {
            game.has_subtype(a, "Equipment")
                || (game.has_subtype(a, "Aura") && game.obj(a).controller == o.controller)
        })
}

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.obj(1).or_else(|| cx.obj(0)) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let attackers: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|p| game.obj(*p).controller == you && game.has_type(*p, CardType::Creature) && is_modified(game, *p))
        .collect();
    for c in attackers {
        if game.obj(c).zone == Zone::Battlefield && game.obj(target).zone == Zone::Battlefield {
            let power = game.power_toughness(c).0;
            deal_damage(game, c, Target::Obj(target), power, false);
        }
    }
    Some(())
}
