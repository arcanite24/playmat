//! Ultimate Magic: Meteor: "If this spell was cast from exile, for each opponent, choose an artifact or land that
//! player controls. Destroy the chosen permanents."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("UltimateMagicMeteor.UltimateMagicMeteorEffect", apply)];

/// If the resolving spell was cast from exile, chooses one artifact or land each opponent controls (without targeting)
/// and destroys the chosen permanents.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let spell = game.obj(src);
    if spell.zone != Zone::Stack || spell.cast_from != Some(Zone::Exile) {
        return Some(());
    }
    let you = cx.controller();
    let rule = item_rule(game, cx.item);
    let mut chosen_all: Vec<ObjId> = Vec::new();
    for opp in game.opponents_of(you) {
        let candidates: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&p| {
                game.obj(p).controller == opp
                    && (game.has_type(p, CardType::Artifact) || game.has_type(p, CardType::Land))
            })
            .collect();
        if candidates.is_empty() {
            continue;
        }
        let chosen = choose_cards(game, d, you, &candidates, &candidates, 1, 1, &rule)?;
        if let Some(&c) = chosen.first() {
            if !chosen_all.contains(&c) {
                chosen_all.push(c);
            }
        }
    }
    for p in chosen_all {
        if game.obj(p).zone == Zone::Battlefield {
            destroy(game, p);
        }
    }
    Some(())
}
