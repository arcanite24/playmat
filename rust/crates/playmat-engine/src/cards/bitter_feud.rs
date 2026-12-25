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
    let mut remaining: Vec<Seat> = (0..game.seats()).filter(|&p| !game.player(p).lost).collect();
    if remaining.len() < 2 {
        return Some(());
    }
    let p1 = pick_player(game, d, you, &remaining)?;
    remaining.retain(|&p| p != p1);
    let p2 = pick_player(game, d, you, &remaining)?;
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
    game.obj_mut(id).add_info(
        "chosen players",
        &format!("Chosen players: {}, {}", log::player(p1), log::player(p2)),
    );
    Some(())
}

fn pick_player(game: &mut Game, d: &mut dyn Decider, you: Seat, players: &[Seat]) -> Option<Seat> {
    let q = Query::Target { players: players.to_vec(), objs: Vec::new(), required: true };
    loop {
        match ask(game, d, you, &q) {
            Answer::Player(p) if players.contains(&p) => return Some(p),
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    }
}

fn chosen_pair(game: &Game, source: ObjId) -> Option<(Seat, Seat)> {
    let zcc = game.obj(source).zcc;
    let p1 = game.get_game_watch(&format!("{PLAYER1_KEY}.{zcc}"), source);
    let p2 = game.get_game_watch(&format!("{PLAYER2_KEY}.{zcc}"), source);
    if p1 > 0 && p2 > 0 {
        Some(((p1 - 1) as Seat, (p2 - 1) as Seat))
    } else {
        None
    }
}

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.amount <= 0 {
        return false;
    }
    let Some((p1, p2)) = chosen_pair(game, cx.source) else {
        return false;
    };
    let target_player = match ev.kind {
        EventType::DamagePlayer => ev.player,
        EventType::DamagePermanent => match ev.target {
            Some(t) if game.obj(t).zone == Zone::Battlefield => game.obj(t).controller,
            _ => return false,
        },
        _ => return false,
    };
    if target_player != p1 && target_player != p2 {
        return false;
    }
    let Some(src) = ev.source else { return false };
    let o = game.obj(src);
    let src_player = match o.zone {
        Zone::Battlefield | Zone::Stack => o.controller,
        _ => o.owner,
    };
    (src_player == p1 || src_player == p2) && src_player != target_player
}

fn double_damage(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = ev.amount.saturating_mul(2);
    false
}
