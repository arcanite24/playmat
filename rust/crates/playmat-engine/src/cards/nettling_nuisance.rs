//! Nettling Nuisance: "Flying. Whenever one or more Faeries you control deal combat damage to a player, that player
//! creates a 4/2 red Pirate creature token with 'This creature can't block.' The token is goaded for the rest of the
//! game."

use super::*;
use crate::state::ResolvedStatic;

const GOAD_FOREVER: &str = "NettlingNuisance.NettlingNuisanceGoadEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("NettlingNuisance.NettlingNuisanceEffect", apply)
        .tokens(&["NettlingNuisancePirateToken"]),
    Handler::requirement(GOAD_FOREVER, goad_applies, &[Require::MustAttack(must_attack)]).lasting(),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(player) = cx.player(0) else { return Some(()) };
    let Some(token) = cx.tokens.first() else { return Some(()) };
    let before: Vec<ObjId> = game.battlefield.iter().copied().collect();
    cx.run_as(
        game,
        d,
        &[EffectDef::CreateTokenEffect {
            token: token.clone(),
            amount: crate::card::Amount::Fixed(1),
            tapped_and_attacking: false,
            tapped: false,
            attacking: false,
            sacrifice_at_end_of_combat: false,
            sacrifice_at_next_end_step: false,
            haste_until_end_of_turn: false,
            also: None,
            attach_source: None,
        }],
        player,
    );
    if d.stopped() {
        return None;
    }
    let added: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|id| !before.contains(id) && game.obj(*id).token)
        .collect();
    let effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardStatic", "handler": GOAD_FOREVER})).ok()?;
    for tok in added {
        let tok_zcc = game.obj(tok).zcc;
        let timestamp = game.timestamp();
        game.card_statics.push(ResolvedStatic {
            effect: effect.clone(),
            source: cx.source_id(),
            controller: you,
            timestamp,
            targets: vec![(Target::Obj(tok), tok_zcc)],
            until_turn_of: None,
            lasting: true,
        });
    }
    Some(())
}

fn goad_applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield && cx.target_obj(game, 0) == Some(id)
}

fn must_attack(_game: &Game, _cx: &StaticCx, _id: ObjId) -> bool {
    true
}
