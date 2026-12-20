//! Valiant Endeavor: "Roll two d6 and choose one result. Destroy each creature with power greater than or equal to
//! that result. Then create a number of 2/2 white Knight creature tokens with vigilance equal to the other result."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("ValiantEndeavor.ValiantEndeavorEffect", apply).tokens(&["KnightToken"])];

/// Rolls two d6 (respecting RollDice replacements and triggers), lets the controller choose which result sets the
/// power threshold for destroying creatures, and creates Knight tokens equal to the other result.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let mut rolls = 2;
    if cards::any_replacement(game, cards::EventType::RollDice) {
        let mut ev = cards::Event {
            amount: 2,
            source: Some(src),
            ..cards::Event::new(cards::EventType::RollDice, you)
        };
        if cards::replace_event(game, &mut ev, 0) {
            return Some(());
        }
        rolls = ev.amount.max(2);
    }
    let mut results = Vec::with_capacity(rolls as usize);
    for _ in 0..rolls {
        results.push(game.rng.next_int_bound(6) + 1);
    }
    let max_roll = results.iter().copied().max().unwrap_or(0);
    let sources = game.trigger_sources();
    let fired = game.triggers(sources, |_, _, seat, t| match t {
        Trigger::OneOrMoreDiceRolled { who } => Game::whose(who, seat, you),
        _ => false,
    });
    for mut t in fired {
        t.x = max_roll;
        game.pending.push(t);
    }
    let first_result = results[0];
    let second_result = results[1];
    let (first, second) = if first_result != second_result
        && ask_choice_bool(
            game,
            d,
            you,
            "Destroy each creature with power greater than or equal to your choice".into(),
            first_result.to_string(),
            second_result.to_string(),
        )? {
        (first_result, second_result)
    } else {
        (second_result, first_result)
    };
    let victims: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.has_type(p, CardType::Creature) && game.power_toughness(p).0 >= first)
        .collect();
    for v in victims {
        if game.obj(v).zone == Zone::Battlefield {
            destroy(game, v);
        }
    }
    if second > 0 {
        if let Some(token) = cx.tokens.first() {
            cx.create_tokens(game, d, token, second);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
