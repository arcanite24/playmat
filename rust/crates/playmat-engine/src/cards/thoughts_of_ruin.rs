//! Thoughts of Ruin: "Each player sacrifices a land for each card in your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ThoughtsOfRuin.ThoughtsOfRuinEffect", apply)];

/// Each player in turn order chooses a land to sacrifice for each card in your hand (or all of their lands if they
/// control that many or fewer), then all chosen lands are sacrificed.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let amount = game.player(you).hand.len();
    if amount == 0 {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let n = game.seats();
    let players: Vec<Seat> = (0..n).map(|k| (you + k) % n).filter(|&p| !game.player(p).lost).collect();
    let mut to_sacrifice = Vec::new();
    for p in players {
        let lands: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| game.obj(id).controller == p && game.has_type(id, CardType::Land))
            .collect();
        if amount >= lands.len() {
            to_sacrifice.extend(lands);
        } else {
            let chosen = choose_cards(game, d, p, &lands, &lands, amount, amount, &rule)?;
            to_sacrifice.extend(chosen);
        }
    }
    for land in to_sacrifice {
        if game.obj(land).zone == Zone::Battlefield {
            sacrifice(game, land);
        }
    }
    Some(())
}
