//! Zagorka, Mother of Sanctum: "Vigilance, trample. At the beginning of your end step, each player may create a
//! tapped land token named Sanctum with \"{T}: Add one mana of any color.\" Each opponent who does can't attack you
//! during their next turn."

use super::*;
use crate::state::ResolvedStatic;

const CANT_ATTACK: &str = "ZagorkaMotherOfSanctum.ZagorkaMotherOfSanctumCantAttackEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ZagorkaMotherOfSanctum.ZagorkaMotherOfSanctumEffect", apply).tokens(&["SanctumToken"]),
    Handler::restriction(CANT_ATTACK, applies_opp, &[Restrict::CantAttack(cant_attack)]),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(token) = cx.tokens.first() else {
        return Some(());
    };
    let you = cx.controller();
    let seats = game.seats();
    for offset in 0..seats {
        let p = (you + offset) % seats;
        let yes = choose_use(
            game,
            d,
            p,
            "Create a tapped land token named Sanctum with \"{T}: Add one mana of any color.\"?",
        )?;
        if !yes {
            continue;
        }
        let eff = EffectDef::CreateTokenEffect {
            token: token.clone(),
            amount: crate::card::Amount::Fixed(1),
            tapped_and_attacking: false,
            tapped: true,
            attacking: false,
            sacrifice_at_end_of_combat: false,
            sacrifice_at_next_end_step: false,
            haste_until_end_of_turn: false,
            also: None,
            additional_tokens: Vec::new(),
            attach_source: None,
        };
        cx.run_as(game, d, &[eff], p);
        if p != you {
            let effect: EffectDef =
                serde_json::from_value(serde_json::json!({"class": "CardStatic", "handler": CANT_ATTACK})).ok()?;
            let timestamp = game.timestamp();
            game.card_statics.push(ResolvedStatic {
                effect,
                source: cx.source_id(),
                controller: you,
                timestamp,
                targets: vec![(Target::Player(p), 0)],
                until_turn_of: Some(you),
                lasting: false,
            });
        }
    }
    Some(())
}

fn applies_opp(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let Some(opp) = cx.target_player(0) else {
        return false;
    };
    game.obj(id).controller == opp && game.active == Some(opp)
}

fn cant_attack(_game: &Game, _cx: &StaticCx, _id: ObjId) -> bool {
    true
}
