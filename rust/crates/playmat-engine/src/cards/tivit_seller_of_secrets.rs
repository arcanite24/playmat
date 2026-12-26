//! Tivit, Seller of Secrets: "Council's dilemma - Whenever Tivit enters or deals combat damage to a player, starting
//! with you, each player votes for evidence or bribery. For each evidence vote, investigate. For each bribery vote,
//! create a Treasure token."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TivitSellerOfSecrets.TivitSellerOfSecretsEffect", apply)
    .effects(&["new InvestigateEffect()"])
    .tokens(&["TreasureToken"])];

/// Runs a two-choice vote starting with the controller (true = Evidence/investigate, false = Bribery/Treasure),
/// honoring `ExtraVoteEffect` (including Tivit's optional extra vote) per `VoteHandler.java`, then investigates
/// for each evidence vote and creates a Treasure token for each bribery vote.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let seats = game.seats();
    let voters: Vec<Seat> =
        (0..seats).map(|offset| (controller + offset) % seats).filter(|&s| !game.player(s).lost).collect();
    let step_total = voters.len();
    let mut evidence_count = 0usize;
    let mut bribery_count = 0usize;
    for (idx, &voter) in voters.iter().enumerate() {
        let step_current = idx + 1;
        let mut mandatory = 0usize;
        let mut optional = 0usize;
        for &b in game.battlefield.iter() {
            let o = game.obj(b);
            if o.controller != voter {
                continue;
            }
            let lost = game.abilities_lost_at(b).is_some();
            let granted = game.granted_abilities(b);
            for a in o.def.abilities.iter().filter(|_| !lost).chain(granted.iter()) {
                if let AbilityDef::SimpleStaticAbility { effects, .. } = a {
                    for e in effects {
                        if let EffectDef::ExtraVoteEffect { optional: is_opt } = e {
                            if *is_opt {
                                optional += 1;
                            } else {
                                mandatory += 1;
                            }
                        }
                    }
                }
            }
        }
        let vote_count = 1 + mandatory + optional;
        for i in 0..vote_count {
            if i > mandatory && !choose_use(game, d, voter, "Use an extra vote?")? {
                continue;
            }
            let step_name = if i > 0 { "extra step" } else { "step" };
            let vote_evidence = ask_choice_bool(
                game,
                d,
                voter,
                format!("Vote, {step_name} {step_current} of {step_total}"),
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
