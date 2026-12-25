//! Bitter Feud: "As Bitter Feud enters, choose two players.
//! If a source controlled by one of the chosen players would deal damage to the other chosen player or a permanent
//! that player controls, that source deals double that damage to that player or permanent instead."

use super::*;

const PLAYER1_KEY: &str = "BitterFeud.p1";
const PLAYER2_KEY: &str = "BitterFeud.p2";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("BitterFeud.BitterFeudEntersBattlefieldEffect", choose_players),
    Handler::replacement(
        "BitterFeud.BitterFeudEffect",
        &[EventType::DamagePlayer, EventType::DamagePermanent],
        applies,
        double_damage,
    ),
];

fn choose_players(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let id = cx.source_id();
    let living = (0..game.seats()).filter(|&p| !game.player(p).lost).count();
    if living < 2 {
        return Some(());
    }
    let tdef = crate::card::TargetDef::ChoosePlayer { min: 2, max: 2 };
    let chosen = choose_target(game, d, you, &tdef, Some(id), "choose two players", false);
    if d.stopped() {
        return None;
    }
    let players: Vec<Seat> = chosen
        .unwrap_or_default()
        .into_iter()
        .filter_map(|t| match t {
            Target::Player(p) => Some(p),
            Target::Obj(_) => None,
        })
        .collect();
    if players.len() < 2 {
        return Some(());
    }
    let (p1, p2) = (players[0], players[1]);
    let zcc = game.obj(id).zcc;
    game.set_game_watch(&format!("{PLAYER1_KEY}.{zcc}"), id, p1 as i32 + 1);
    game.set_game_watch(&format!("{PLAYER2_KEY}.{zcc}"), id, p2 as i32 + 1);
    if log::kept(game) {
        log::inform(
            game,
            format!(
                "{}: {} has chosen {} and {}",
                log::object(game, id),
                log::player(you),
                log::player(p1),
                log::player(p2)
            ),
        );
    }
    game.obj_mut(id).add_info("chosen players", &format!("Chosen players: {}, {}", log::player(p1), log::player(p2)));
    Some(())
}

/// XMage's `BitterFeudEffect.checksEventType` checks `DAMAGE_PERMANENT && DAMAGE_PLAYER`, so it never applies.
fn applies(_game: &Game, _cx: &StaticCx, _ev: &Event) -> bool {
    false
}

fn double_damage(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = ev.amount.saturating_mul(2);
    false
}
