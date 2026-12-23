//! Resplendent Marshal: "When Resplendent Marshal enters or dies, you may exile another creature card from your
//! graveyard. When you do, put a +1/+1 counter on each creature you control other than Resplendent Marshal that
//! shares a creature type with the exiled card."

use super::gain_all_creature_types_attached_effect::CREATURE_TYPES;
use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("ResplendentMarshal.ResplendentMarshalEffect", apply)];

fn shares_creature_type(game: &Game, perm: ObjId, card: ObjId) -> bool {
    let card_def = &game.obj(card).def;
    let perm_all = game.obj(perm).def.all_creature_types;
    if perm_all && card_def.all_creature_types {
        return true;
    }
    if perm_all {
        return card_def
            .subtypes
            .iter()
            .any(|s| CREATURE_TYPES.iter().any(|ct| ct.eq_ignore_ascii_case(s)));
    }
    if card_def.all_creature_types {
        return CREATURE_TYPES.iter().any(|ct| game.has_subtype(perm, ct));
    }
    card_def
        .subtypes
        .iter()
        .any(|s| CREATURE_TYPES.iter().any(|ct| ct.eq_ignore_ascii_case(s)) && game.has_subtype(perm, s))
}

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let Some(exiled) = cx.obj(0) else { return Some(()) };
    let targets: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            id != src
                && game.obj(id).controller == you
                && game.has_type(id, CardType::Creature)
                && shares_creature_type(game, id, exiled)
        })
        .collect();
    for id in targets {
        add_counters_by(game, id, "+1/+1", 1, Some(you));
    }
    Some(())
}
