//! Cephalid Facetaker: "At the beginning of combat on your turn, you may have Cephalid Facetaker become a copy of
//! another target creature until end of turn, except it's 1/4 and has 'This creature can't be blocked.'"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CephalidFacetaker.CephalidFacetakerEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some(creature) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(creature).zone != Zone::Battlefield {
        return Some(());
    }
    let mut copy = (*game.obj(creature).copiable()).clone();
    copy.remove_pt_cda();
    copy.power = 1;
    copy.toughness = 4;
    copy.abilities.push(AbilityDef::CantBeBlockedSourceAbility);
    become_copy_until_end_of_turn(game, cx.source_id(), Arc::new(copy));
    Some(())
}
