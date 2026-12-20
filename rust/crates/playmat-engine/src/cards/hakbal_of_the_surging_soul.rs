//! Hakbal of the Surging Soul: "At the beginning of combat on your turn, each Merfolk creature you control explores."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HakbalOfTheSurgingSoul.HakbalOfTheSurgingSoulExploreEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            o.controller == you
                && !o.phased_out
                && game.has_type(id, CardType::Creature)
                && game.has_subtype(id, "Merfolk")
        })
        .collect();
    let msg = "Choose order for Merfolk to explore? (Note: You will need to set \"Auto-choose targets for player:\" to \"Off\" in Preferences.)";
    let order = if choose_use(game, d, you, msg)? {
        let n = creatures.len();
        choose_cards(game, d, you, &creatures, &creatures, n, n, "")?
    } else {
        creatures
    };
    for c in order {
        if !explore(game, d, you, c) {
            return None;
        }
    }
    Some(())
}
