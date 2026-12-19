//! Trazyn the Infinite: "Deathtouch. Prismatic Gallery - As long as Trazyn the Infinite is on the battlefield, it
//! has all activated abilities of all artifact cards in your graveyard."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::continuous("TrazynTheInfinite.TrazynTheInfiniteEffect", itself, Layer::Ability(gives))];

fn itself(_: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source
}

/// All activated abilities (activated and mana abilities) of all artifact cards in your graveyard, deduplicated like
/// Java's `Collectors.toSet()`.
fn gives(game: &Game, cx: &StaticCx, _: ObjId) -> Vec<AbilityDef> {
    if game.obj(cx.source).zone != Zone::Battlefield {
        return Vec::new();
    }
    let mut out = Vec::new();
    for &card in &game.player(cx.controller).graveyard {
        let o = game.obj(card);
        if !o.is(CardType::Artifact) {
            continue;
        }
        for a in &o.def.abilities {
            let elsewhere = matches!(
                a,
                AbilityDef::CyclingAbility { .. }
                    | AbilityDef::ChannelAbility { .. }
                    | AbilityDef::NinjutsuAbility { .. }
                    | AbilityDef::TurnFaceUpAbility { .. }
                    | AbilityDef::GraveyardActivatedAbility { .. }
            );
            if !elsewhere && (a.activated().is_some() || a.mana().is_some()) && !out.contains(a) {
                out.push(a.clone());
            }
        }
    }
    out
}
