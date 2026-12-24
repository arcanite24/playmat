//! Join the Collective: "Destroy all creatures. Create X 1/1 colorless Borg artifact creature tokens, where X is
//! the number of nonartifact creatures destroyed this way."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("JoinTheCollective.JoinTheCollectiveEffect", apply).tokens(&["BorgToken"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.has_type(p, CardType::Creature))
        .collect();
    let mut count = 0;
    for p in creatures {
        if game.obj(p).zone != Zone::Battlefield {
            continue;
        }
        let was_artifact = game.has_type(p, CardType::Artifact);
        let old_zcc = game.obj(p).zcc;
        destroy(game, p);
        if (game.obj(p).zone != Zone::Battlefield || game.obj(p).zcc != old_zcc) && !was_artifact {
            count += 1;
        }
    }
    if count > 0 {
        state_based_actions(game);
        let e = EffectDef::CreateTokenEffect {
            token: cx.tokens[0].clone(),
            amount: crate::card::Amount::Fixed(count),
            tapped_and_attacking: false,
            tapped: true,
            attacking: false,
            sacrifice_at_end_of_combat: false,
            sacrifice_at_next_end_step: false,
            haste_until_end_of_turn: false,
            also: None,
            additional_tokens: Vec::new(),
            attach_source: None,
        };
        cx.run(game, d, &[e]);
    }
    Some(())
}
