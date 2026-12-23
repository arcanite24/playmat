//! Rex, Cyber-Hound: "Pay {E}{E}: Choose target creature card in a graveyard. Exile it with a brain counter on it.
//! Activate only as a sorcery. Rex, Cyber-Hound has all activated abilities of all cards in exile with brain counters
//! on them."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("RexCyberHound.RexCyberhoundTargetEffect", apply),
    Handler::continuous("RexCyberHound.RexCyberhoundContinuousEffect", affects, Layer::Ability(gives)),
];

/// Exiles the targeted creature card from a graveyard and puts a brain counter on it if it entered exile.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        put_counters(game, card, "brain", 1, cx.controller());
    }
    Some(())
}

fn brain_cards(game: &Game) -> Vec<ObjId> {
    game.exile.iter().copied().filter(|&c| game.obj(c).counter("brain") > 0).collect()
}

fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source && !brain_cards(game).is_empty()
}

fn gives(game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    let mut out = Vec::new();
    for card in brain_cards(game) {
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
