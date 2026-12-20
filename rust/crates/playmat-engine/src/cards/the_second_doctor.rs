//! The Second Doctor: "Players have no maximum hand size. How Civil of You - At the beginning of your end step, each
//! player may draw a card. Each opponent who does can't attack you or permanents you control during their next turn."

use super::*;
use crate::state::ResolvedStatic;

const CANT_ATTACK: &str = "TheSecondDoctor.TheSecondDoctorCantAttackEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("TheSecondDoctor.TheSecondDoctorEffect", apply),
    Handler::restriction(CANT_ATTACK, cant_attack_applies, &[Restrict::CantAttack(always_true)]),
];

/// In turn order starting with the controller, each player may draw a card. Each opponent who draws a card this way
/// cannot attack the controller or permanents they control during that opponent's next turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let seats = game.seats();
    let order: Vec<Seat> = (0..seats).map(|i| (you + i) % seats).filter(|&p| !game.player(p).lost).collect();
    for p in order {
        if !choose_use(game, d, p, "Draw a card ?")? {
            continue;
        }
        let before = game.player(p).drawn;
        draw(game, p, 1);
        if game.player(p).drawn > before && p != you {
            let effect: EffectDef =
                serde_json::from_value(serde_json::json!({"class": "CardStatic", "handler": CANT_ATTACK})).ok()?;
            let timestamp = game.timestamp();
            game.card_statics.push(ResolvedStatic {
                effect,
                source: src,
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

/// Applies during the chosen opponent's turn to creatures that opponent controls.
fn cant_attack_applies(game: &Game, cx: &StaticCx, attacker: ObjId) -> bool {
    let Some(opp) = cx.target_player(0) else { return false };
    game.active == Some(opp) && game.obj(attacker).controller == opp && game.has_type(attacker, CardType::Creature)
}

fn always_true(_game: &Game, _cx: &StaticCx, _id: ObjId) -> bool {
    true
}
