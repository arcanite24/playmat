//! Hazezon Tamar: "When Hazezon Tamar enters, create X 1/1 Sand Warrior creature tokens that are red, green, and
//! white at the beginning of your next upkeep, where X is the number of lands you control at that time."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("HazezonTamar.HazezonTamarEntersEffect", apply).tokens(&["SandWarriorToken"])];

/// Schedules a delayed trigger for the controller's next upkeep creating one 1/1 Sand Warrior token per land they
/// control at that time.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(token) = cx.tokens.first() else { return Some(()) };
    let amount = Amount::Of(crate::card::Value::Permanents {
        filter: Filter(vec![
            Pred::Type { t: CardType::Land },
            Pred::Controller { who: "you".into() },
        ]),
    });
    let delayed = Delayed {
        rule: "At the beginning of your next upkeep, create X 1/1 Sand Warrior creature tokens that are red, green, \
               and white, where X is the number of lands you control at that time."
            .into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::CreateTokenEffect {
            token: token.clone(),
            amount,
            tapped_and_attacking: false,
            tapped: false,
            attacking: false,
            sacrifice_at_end_of_combat: false,
            sacrifice_at_next_end_step: false,
            haste_until_end_of_turn: false,
            also: None,
            additional_tokens: Vec::new(),
            attach_source: None,
        }],
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_first_upkeep
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), cx.controller()) });
    Some(())
}
