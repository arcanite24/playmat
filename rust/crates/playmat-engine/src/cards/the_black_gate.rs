//! The Black Gate: "{1}{B}, {T}: Choose a player with the most life or tied for most life. Target creature can't be
//! blocked by creatures that player controls this turn."

use super::*;
use crate::state::ResolvedStatic;

const CANT_BLOCK: &str = "TheBlackGate.BlackGateCantBlock";
const RESTRICT: &[Restrict] = &[Restrict::CantBeBlocked(cant_block)];

pub const HANDLERS: &[Handler] = &[
    Handler::effect("TheBlackGate.BlackGateEffect", apply),
    Handler::restriction(CANT_BLOCK, affects, RESTRICT),
];

fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield && cx.target_obj(game, 0) == Some(id)
}

fn cant_block(game: &Game, cx: &StaticCx, _attacker: ObjId, blocker: ObjId) -> bool {
    cx.target_player(1).is_some_and(|p| game.obj(blocker).controller == p)
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(creature) = cx.obj(0) else { return Some(()) };
    if game.obj(creature).zone != Zone::Battlefield {
        return Some(());
    }
    let seats = game.seats();
    let mut max_life = i32::MIN;
    let mut living = Vec::new();
    for offset in 0..seats {
        let p = (you + offset) % seats;
        if game.player(p).lost {
            continue;
        }
        let life = game.player(p).life;
        if life > max_life {
            max_life = life;
        }
        living.push(p);
    }
    let leaders: Vec<Seat> = living.into_iter().filter(|p| game.player(*p).life == max_life).collect();
    if leaders.is_empty() {
        return Some(());
    }
    let chosen = loop {
        match ask(game, d, you, &Query::Target { players: leaders.clone(), objs: Vec::new(), required: true }) {
            Answer::Player(p) if leaders.contains(&p) => break p,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    if log::kept(game) {
        log::inform(
            game,
            format!("{} chose {} ({})", log::player(you), log::player(chosen), log::object(game, cx.source_id())),
        );
    }
    if let Ok(handler) = serde_json::from_value::<StaticHandler>(serde_json::json!(CANT_BLOCK)) {
        let creature_zcc = game.obj(creature).zcc;
        let timestamp = game.timestamp();
        game.card_statics.push(ResolvedStatic {
            effect: EffectDef::CardStatic {
                handler,
                args: Vec::new(),
                effects: Vec::new(),
                filters: Vec::new(),
                abilities: Vec::new(),
            },
            source: cx.source_id(),
            controller: you,
            timestamp,
            targets: vec![(Target::Obj(creature), creature_zcc), (Target::Player(chosen), 0)],
            until_turn_of: None,
            lasting: false,
        });
    }
    Some(())
}
