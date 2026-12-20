//! Patchwork Crawler: "{2}{U}: Exile target creature card from your graveyard and put a +1/+1 counter on Patchwork
//! Crawler. Patchwork Crawler has all activated abilities of all creature cards exiled with it."

use super::*;
use crate::card::AbilityDef;

pub const HANDLERS: &[Handler] =
    &[Handler::continuous("PatchworkCrawler.PatchworkCrawlerEffect", affects, Layer::Ability(gives))];

fn exiled_creatures(game: &Game, src: ObjId) -> Vec<ObjId> {
    let zcc = game.obj(src).zcc;
    let mut out = Vec::new();
    for &(s, z, c) in &game.exiled_for_source {
        if s == src
            && z == zcc
            && game.obj(c).zone == Zone::Exile
            && game.has_type(c, CardType::Creature)
            && !out.contains(&c)
        {
            out.push(c);
        }
    }
    out
}

fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source && !exiled_creatures(game, cx.source).is_empty()
}

/// Grants all activated and mana abilities that work on the battlefield from each creature card exiled with this
/// permanent (mirroring `conspicuous_snoop.rs`).
fn gives(game: &Game, cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    let mut out = Vec::new();
    for card in exiled_creatures(game, cx.source) {
        for a in &game.obj(card).def.abilities {
            let elsewhere = matches!(
                a,
                AbilityDef::CyclingAbility { .. }
                    | AbilityDef::ChannelAbility { .. }
                    | AbilityDef::NinjutsuAbility { .. }
                    | AbilityDef::TurnFaceUpAbility { .. }
                    | AbilityDef::GraveyardActivatedAbility { .. }
            );
            if !elsewhere && (a.activated().is_some() || a.mana().is_some()) {
                out.push(a.clone());
            }
        }
    }
    out
}
