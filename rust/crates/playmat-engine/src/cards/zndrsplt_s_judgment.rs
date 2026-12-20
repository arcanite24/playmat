//! Zndrsplt's Judgment: "For each player, choose friend or foe. Each friend creates a token that's a copy of a creature
//! they control. Each foe returns a creature they control to its owner's hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ZndrspltsJudgment.ZndrspltsJudgmentEffect", apply)];

/// Chooses friend or foe for each living player in turn order; each friend chooses a creature they control and creates
/// a token copy of it; each foe chooses a creature they control and returns it to its owner's hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut friends = Vec::new();
    let mut foes = Vec::new();
    for i in 0..seats {
        let p = (you + i) % seats;
        if game.player(p).lost {
            continue;
        }
        if choose_use(game, d, you, &format!("Is {} friend or foe?", log::player(p)))? {
            friends.push(p);
        } else {
            foes.push(p);
        }
    }
    let rule = item_rule(game, cx.item);
    for p in friends {
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&o| !game.obj(o).phased_out && game.obj(o).controller == p && game.has_type(o, CardType::Creature))
            .collect();
        if creatures.is_empty() {
            continue;
        }
        if let Some(&picked) = choose_cards(game, d, p, &creatures, &creatures, 1, 1, &rule)?.first() {
            token_copy_with(game, d, picked, p, None, false);
            if d.stopped() {
                return None;
            }
        }
    }
    for p in foes {
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&o| !game.obj(o).phased_out && game.obj(o).controller == p && game.has_type(o, CardType::Creature))
            .collect();
        if creatures.is_empty() {
            continue;
        }
        if let Some(&picked) = choose_cards(game, d, p, &creatures, &creatures, 1, 1, &rule)?.first() {
            game.move_to(picked, Zone::Hand);
        }
    }
    Some(())
}
