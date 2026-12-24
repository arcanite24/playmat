//! Blood Money: "Destroy all creatures. For each nontoken creature destroyed this way, you create a tapped Treasure
//! token."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("BloodMoney.BloodMoneyEffect", apply).tokens(&["TreasureToken"])];

/// Destroys all active creatures, then creates that many tapped Treasure tokens for nontoken creatures destroyed.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|o| !game.obj(*o).phased_out && game.has_type(*o, CardType::Creature))
        .collect();
    let mut count = 0;
    for p in creatures {
        if game.obj(p).zone != Zone::Battlefield || game.obj(p).phased_out {
            continue;
        }
        let zcc = game.obj(p).zcc;
        let is_token = game.obj(p).token;
        destroy(game, p);
        let destroyed = game.obj(p).zone != Zone::Battlefield || game.obj(p).zcc != zcc;
        if destroyed && !is_token {
            count += 1;
        }
    }
    if count > 0 {
        let e = EffectDef::CreateTokenEffect {
            token: cx.tokens[0].clone(),
            amount: Amount::Fixed(count),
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
