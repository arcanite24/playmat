//! Quest for Ancient Secrets: "Remove five quest counters from Quest for Ancient Secrets and sacrifice it: Target
//! player shuffles their graveyard into their library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("QuestForAncientSecrets.QuestForAncientSecretsEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else { return Some(()) };
    let gy = game.player(player).graveyard.clone();
    if !put_on_library(game, d, player, &gy, false, false) {
        return None;
    }
    let mut library = std::mem::take(&mut game.player_mut(player).library);
    game.rng.shuffle(&mut library);
    game.player_mut(player).library = library;
    Some(())
}
