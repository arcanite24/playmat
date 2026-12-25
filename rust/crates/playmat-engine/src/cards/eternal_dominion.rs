//! Eternal Dominion: "Search target opponent's library for an artifact, creature, enchantment, or land card, put it
//! onto the battlefield under your control, then that player shuffles."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EternalDominion.EternalDominionEffect", apply)];

/// Searches target opponent's library for an artifact, creature, enchantment, or land card, puts it onto the
/// battlefield under the controller's control, then shuffles that opponent's library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opponent) = cx.player(0) else { return Some(()) };
    if !cards::cant_search_library(game, you, opponent, cx.source_id()) {
        let mut shown = game.player(opponent).library.clone();
        if let Some(n) = cards::search_limit(game, you, opponent) {
            shown.truncate(n);
        }
        shown.sort_by(|a, b| game.obj(*a).name().cmp(game.obj(*b).name()));
        let matches: Vec<ObjId> = shown
            .iter()
            .copied()
            .filter(|&c| {
                game.has_type(c, CardType::Artifact)
                    || game.has_type(c, CardType::Creature)
                    || game.has_type(c, CardType::Enchantment)
                    || game.has_type(c, CardType::Land)
            })
            .collect();
        game.searching = Some((shown.clone(), Vec::new()));
        let chosen =
            choose_cards(game, d, you, &shown, &matches, 0, 1, "an artifact, creature, enchantment, or land card");
        game.searching = None;
        let chosen = chosen?;
        let sources = game.trigger_sources();
        let fired =
            game.triggers(sources, |_, _, seat, t| matches!(t, Trigger::OpponentSearchesLibrary) && seat != you);
        game.pending.extend(fired);
        if let Some(card) = chosen.first().copied() {
            if game.obj(card).zone == Zone::Library && can_enter_as_aura(game, you, card) {
                put_onto_battlefield(game, d, card, you);
            }
        }
    }
    let mut library = game.player(opponent).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(opponent).library = library;
    Some(())
}

/// CR 303.4g (`ZonesHandler`): an Aura put onto the battlefield without being cast remains in its current zone if
/// there is no legal object or player for it to enchant.
fn can_enter_as_aura(game: &Game, you: Seat, card: ObjId) -> bool {
    let def = &game.obj(card).def;
    if !def.has_subtype("Aura") {
        return true;
    }
    let Some(target) = def.spell.targets.first() else {
        return true;
    };
    let (players, objs) = possible_targets(game, you, target, Some(card));
    !players.is_empty() || objs.iter().any(|&o| o != card)
}
