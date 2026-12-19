//! Canoptek Scarab Swarm: "Feeder Mandibles - When Canoptek Scarab Swarm enters, exile target player's graveyard. For
//! each artifact or land card exiled this way, create a 1/1 colorless Insect artifact creature token with flying."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CanoptekScarabSwarm.CanoptekScarabSwarmEffect", apply)
    .tokens(&["InsectColorlessArtifactToken"])];

/// Counts artifact and land cards in target player's graveyard, exiles the graveyard, then creates that many tokens.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.player(0) else { return Some(()) };
    let graveyard = game.player(target).graveyard.clone();
    let count = graveyard
        .iter()
        .filter(|c| game.has_type(**c, CardType::Artifact) || game.has_type(**c, CardType::Land))
        .count();
    for c in graveyard {
        if game.obj(c).zone == Zone::Graveyard {
            game.move_to(c, Zone::Exile);
        }
    }
    if count > 0 {
        if let Some(tok) = cx.tokens.first() {
            cx.create_tokens(game, d, tok, count as i32);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
