//! Icatian Skirmishers: "Whenever Icatian Skirmishers attacks, all creatures banded with it gain first strike
//! until end of turn." (`IcatianSkirmishersEffect`)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("IcatianSkirmishers.IcatianSkirmishersEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let banded = game.obj(src).banded_cards.clone();
    for id in banded {
        let o = game.obj(id);
        if o.zone == Zone::Battlefield && o.banded_cards.contains(&src) {
            grant(game, id, &AbilityDef::FirstStrikeAbility);
        }
    }
    Some(())
}
