//! Mirror Golem: "Imprint - When Mirror Golem enters the battlefield, you may exile target card from a graveyard."

use super::*;

use crate::card::{Filter, Pred};

pub const HANDLERS: &[Handler] = &[
    Handler::effect("MirrorGolem.MirrorGolemImprintEffect", apply),
    Handler::continuous("MirrorGolem.MirrorGolemEffect", affects_self, Layer::Ability(protection_from_types)),
];

/// Exiles the targeted card from a graveyard and, if Mirror Golem is still on the battlefield, links and imprints it.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else {
        return Some(());
    };
    let (src, zcc) = cx.source;
    let on_bf = cx.source_on_battlefield(game);
    game.move_to(card, Zone::Exile);
    if on_bf && game.obj(card).zone == Zone::Exile {
        game.obj_mut(card).exiled_with = Some((src, zcc));
        game.exiled_for_source.push((src, zcc, card));
        let name = game.obj(card).name().to_string();
        game.obj_mut(src).add_info("imprint", &format!("[Imprinted card - {name}]"));
    }
    Some(())
}

fn affects_self(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source && game.obj(id).zone == Zone::Battlefield
}

/// Grants protection from each card type of the card imprinted with Mirror Golem.
fn protection_from_types(game: &Game, cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    let zcc = game.obj(cx.source).zcc;
    let mut out = Vec::new();
    for &(s, z, c) in &game.exiled_for_source {
        if s == cx.source && z == zcc && game.obj(c).zone == Zone::Exile {
            for &t in &game.obj(c).def.types {
                out.push(AbilityDef::ProtectionAbility {
                    filter: Filter(vec![Pred::Type { t }]),
                    permanent_only: false,
                });
            }
        }
    }
    out
}
