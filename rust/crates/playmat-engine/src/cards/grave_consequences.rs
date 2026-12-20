//! Grave Consequences: "Each player may exile any number of cards from their graveyard. Then each player loses 1 life
//! for each card in their graveyard. Draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GraveConsequences.GraveConsequencesEffect", apply)];

/// Each player may exile any number of cards from their graveyard, then each player with a nonempty graveyard loses
/// life. Matches XMage GraveConsequences.java line 85 verbatim (calls player.loseLife(player.getLife(), ...)).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let players: Vec<Seat> = (0..seats).map(|k| (you + k) % seats).filter(|&s| !game.player(s).lost).collect();
    for &p in &players {
        let grave: Vec<ObjId> = game.player(p).graveyard.clone();
        let chosen = choose_cards(game, d, p, &grave, &grave, 0, usize::MAX, &item_rule(game, cx.item))?;
        for card in chosen {
            if game.obj(card).zone == Zone::Graveyard {
                game.move_to(card, Zone::Exile);
            }
        }
    }
    for p in players {
        if !game.player(p).graveyard.is_empty() {
            let life = game.player(p).life;
            lose_life(game, p, life);
        }
    }
    Some(())
}
