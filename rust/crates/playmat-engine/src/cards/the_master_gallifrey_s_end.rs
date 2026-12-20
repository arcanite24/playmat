//! The Master, Gallifrey's End: "Make Them Pay - Whenever a nontoken artifact creature you control dies, you may
//! exile it. If you do, choose an opponent with the most life among your opponents. That player faces a villainous
//! choice - They lose 4 life, or you create a token that's a copy of that card."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("TheMasterGallifreysEnd.TheMasterGallifreysEndEffect", apply)];

/// Exiles the dying card; if moved to exile, chooses an opponent tied for the most life among opponents and has them
/// face the villainous choice: lose 4 life, or the controller creates a token copy of the exiled card.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let targets = cx.objs(0);
    if targets.is_empty() {
        return Some(());
    }
    let mut exiled: Vec<ObjId> = Vec::new();
    for c in targets {
        if game.obj(c).zone == Zone::Graveyard {
            game.move_to(c, Zone::Exile);
            if game.obj(c).zone == Zone::Exile {
                exiled.push(c);
            }
        }
    }
    if exiled.is_empty() {
        return Some(());
    }
    let opps: Vec<Seat> = game.opponents_of(you).into_iter().filter(|&p| !game.player(p).lost).collect();
    let Some(max_life) = opps.iter().map(|&p| game.player(p).life).max() else {
        return Some(());
    };
    let most: Vec<Seat> = opps.into_iter().filter(|&p| game.player(p).life == max_life).collect();
    let opp = loop {
        match ask(game, d, you, &Query::Target { players: most.clone(), objs: Vec::new(), required: true }) {
            Answer::Player(p) if most.contains(&p) => break p,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let message = format!(
        "Choose one: Lose 4 life (Yes), or {} creates a token that's a copy of the exiled card (No)?",
        log::player(you)
    );
    if choose_use(game, d, opp, &message)? {
        lose_life(game, opp, 4);
    } else {
        for c in exiled {
            token_copy(game, d, c, you, None);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
