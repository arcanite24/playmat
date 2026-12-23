//! Galadriel, Elven-Queen: "Will of the council: At the beginning of combat on your turn, if another Elf entered
//! under your control this turn, starting with you, each player votes for dominion or guidance. If dominion gets more
//! votes, the Ring tempts you, then you put a +1/+1 counter on your Ring-bearer. If guidance gets more votes or the
//! vote is tied, draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("GaladrielElvenQueen.GaladrielElvenQueenEffect", apply),
    Handler::condition("GaladrielElvenQueen.GaladrielElvenQueenCondition", another_elf_entered),
];

/// True when another Elf entered the battlefield under your control this turn.
fn another_elf_entered(game: &Game, you: Seat, source: ObjId) -> bool {
    let src_zcc = game.obj(source).zcc;
    game.watch.entered_permanents.iter().any(|&(id, zcc, ctrl)| {
        ctrl == you
            && !(id == source && zcc == src_zcc)
            && game.obj(id).def.subtypes.iter().any(|s| s == "Elf")
    })
}

/// Starting with the controller, each living player votes for dominion (true) or guidance (false).
/// If dominion gets more votes, the Ring tempts you and you put a +1/+1 counter on your Ring-bearer.
/// Otherwise, draw a card.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let players: Vec<Seat> = (0..seats)
        .map(|i| (you + i) % seats)
        .filter(|&s| !game.player(s).lost)
        .collect();
    let mut dominion = 0;
    let mut guidance = 0;
    for seat in players {
        let choice = choose_use(game, d, seat, "Dominion or Guidance?")?;
        if choice {
            dominion += 1;
            if log::kept(game) {
                log::inform(game, format!("{} voted for Dominion", log::player(seat)));
            }
        } else {
            guidance += 1;
            if log::kept(game) {
                log::inform(game, format!("{} voted for Guidance", log::player(seat)));
            }
        }
    }
    if dominion > guidance {
        if !tempt_with_the_ring(game, d, you) {
            return None;
        }
        let ringbearer = game
            .battlefield
            .iter()
            .copied()
            .find(|&id| game.obj(id).controller == you && game.obj(id).ring_bearer);
        if let Some(rb) = ringbearer {
            add_counters_by(game, rb, "+1/+1", 1, Some(you));
        }
    } else {
        draw(game, you, 1);
    }
    Some(())
}
