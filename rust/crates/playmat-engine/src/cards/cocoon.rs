//! Cocoon: "Enchant creature you control. When Cocoon enters the battlefield, tap enchanted creature and put three
//! pupa counters on Cocoon. Enchanted creature doesn't untap during your untap step if Cocoon has a pupa counter on
//! it. At the beginning of your upkeep, remove a pupa counter from Cocoon. If you can't, sacrifice it, put a +1/+1
//! counter on enchanted creature, and that creature gains flying."

use super::*;
use crate::state::Grant;

pub const HANDLERS: &[Handler] = &[Handler::effect("Cocoon.CocoonEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let on_bf = cx.source_on_battlefield(game);
    let pupa = if on_bf {
        game.obj(src).counter("pupa")
    } else {
        game.obj(src).lki_counters.iter().find(|(n, _)| n == "pupa").map_or(0, |(_, k)| *k)
    };
    if pupa > 0 {
        if on_bf {
            if let Some(c) = game.obj_mut(src).counters.iter_mut().find(|(n, _)| n == "pupa") {
                c.1 -= 1;
            }
            game.obj_mut(src).counters.retain(|(_, k)| *k > 0);
        }
        return Some(());
    }
    let enchanted = if on_bf {
        game.attached(src)
    } else {
        game.obj(src).lki_attached_to.map(|(a, _)| a)
    };
    if on_bf {
        sacrifice(game, src);
    }
    if let Some(target) = enchanted {
        if game.obj(target).zone == Zone::Battlefield {
            add_counters_by(game, target, "+1/+1", 1, Some(cx.controller()));
            let zcc = game.obj(target).zcc;
            Arc::make_mut(&mut game.grants).push(Grant {
                target,
                zcc,
                ability: AbilityDef::FlyingAbility,
                until_end_of_turn: false,
                until_turn_of: None,
            });
        }
    }
    Some(())
}
