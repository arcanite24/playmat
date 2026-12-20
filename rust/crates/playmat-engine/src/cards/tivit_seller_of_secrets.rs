//! Tivit, Seller of Secrets: "Council's dilemma - Whenever Tivit enters or deals combat damage to a player, starting
//! with you, each player votes for evidence or bribery. For each evidence vote, investigate. For each bribery vote,
//! create a Treasure token."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TivitSellerOfSecrets.TivitSellerOfSecretsEffect", apply)
    .effects(&["new InvestigateEffect()"])
    .tokens(&["TreasureToken"])];

/// Runs a two-choice vote starting with the controller (true = Evidence/investigate, false = Bribery/Treasure),
/// then investigates for each evidence vote and creates a Treasure token for each bribery vote.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let seats = game.seats();
    let mut evidence_count = 0usize;
    let mut bribery_count = 0usize;
    for offset in 0..seats {
        let voter = (controller + offset) % seats;
        if game.player(voter).lost {
            continue;
        }
        let vote_evidence = ask_choice_bool(
            game,
            d,
            voter,
            format!("Vote, step {} of {}", offset + 1, seats),
            "Evidence (investigate)",
            "Bribery (treasure)",
        )?;
        if vote_evidence {
            evidence_count += 1;
            if log::kept(game) {
                log::inform(game, format!("{} votes for Evidence (investigate)", log::player(voter)));
            }
        } else {
            bribery_count += 1;
            if log::kept(game) {
                log::inform(game, format!("{} votes for Bribery (treasure)", log::player(voter)));
            }
        }
    }
    if evidence_count > 0 {
        for _ in 0..evidence_count {
            cx.run(game, d, cx.effects);
            if d.stopped() {
                return None;
            }
        }
    }
    if bribery_count > 0 {
        if let Some(token) = cx.tokens.first() {
            cx.create_tokens(game, d, token, bribery_count as i32);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
