//! Dack Fayden, Helping Hand: "When Dack Fayden enters, reveal cards from the top of your library until you reveal X
//! creature cards, where X is the number of opponents you have. Put those creature cards onto the battlefield, then
//! shuffle. They're goaded for the rest of the game. For each of those permanents, choose a different opponent. Each
//! opponent gains control of the permanent for which they were chosen."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("DackFaydenHelpingHand.DackFaydenHelpingHandEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, src_zcc) = cx.source;
    let opps: Vec<Seat> = game.opponents_of(you);
    let x = opps.len();
    let mut creatures: Vec<ObjId> = Vec::new();
    if x > 0 {
        let mut revealed: Vec<(ObjId, Zone)> = Vec::new();
        for card in game.player(you).library.iter().copied() {
            revealed.push((card, Zone::Library));
            if game.obj(card).def.is(CardType::Creature) {
                creatures.push(card);
                if creatures.len() >= x {
                    break;
                }
            }
        }
        if !revealed.is_empty() {
            game.revealed.push(crate::state::Revealed {
                source: src,
                zcc: src_zcc,
                paren: false,
                cards: revealed,
            });
        }
        for &card in &creatures {
            if game.obj(card).zone == Zone::Library {
                put_onto_battlefield(game, d, card, you);
                if d.stopped() {
                    return None;
                }
            }
        }
    }
    let mut library = game.player(you).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;

    let permanents: Vec<ObjId> =
        creatures.into_iter().filter(|&c| game.obj(c).zone == Zone::Battlefield).collect();
    for &p in &permanents {
        let zcc = game.obj(p).zcc;
        // Sentinel goader seat never matches an active player, keeping the permanent goaded for the rest of the game.
        game.goaded.push((p, zcc, usize::MAX));
    }

    let mut available: Vec<Seat> = opps.into_iter().filter(|&s| !game.player(s).lost).collect();
    let mut assignments: Vec<(ObjId, Seat)> = Vec::new();
    for &p in &permanents {
        if available.is_empty() {
            break;
        }
        let ans = ask(
            game,
            d,
            you,
            &Query::Target { players: available.clone(), objs: Vec::new(), required: true },
        );
        let chosen = match ans {
            Answer::Player(s) if available.contains(&s) => s,
            Answer::Stop => return None,
            _ => {
                if d.stopped() {
                    return None;
                }
                available[0]
            }
        };
        available.retain(|&s| s != chosen);
        assignments.push((p, chosen));
        if log::kept(game) {
            log::inform(
                game,
                format!("{} chose {} for {}", log::player(you), log::player(chosen), log::object(game, p)),
            );
        }
    }

    if !assignments.is_empty() {
        for (p, opp) in assignments {
            if game.obj(p).zone == Zone::Battlefield {
                let before = game.obj(p).controller;
                let zcc = game.obj(p).zcc;
                game.control_changes.push(crate::state::ControlChange {
                    target: p,
                    zcc,
                    to: opp,
                    before,
                    until: crate::state::ControlUntil::Forever,
                });
                if before != opp {
                    set_controller(game, p, opp);
                }
            }
        }
        refresh_control(game);
    }
    Some(())
}
