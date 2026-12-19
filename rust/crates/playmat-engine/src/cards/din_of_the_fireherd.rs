//! Din of the Fireherd: "Create a 5/5 black and red Elemental creature token. Target opponent sacrifices a creature for
//! each black creature you control, then sacrifices a land for each red creature you control."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("DinOfTheFireherd.DinOfTheFireherdEffect", apply).tokens(&["DinOfTheFireherdToken"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    if let Some(tok) = cx.tokens.first() {
        cx.create_tokens(game, d, tok, 1);
        if d.stopped() {
            return None;
        }
    }
    let mut black = 0i32;
    let mut red = 0i32;
    for p in game.battlefield.iter().copied() {
        if game.obj(p).controller == controller && !game.obj(p).phased_out && game.has_type(p, CardType::Creature) {
            let colors = game.colors(p);
            if colors.contains(&crate::card::Color::B) {
                black += 1;
            }
            if colors.contains(&crate::card::Color::R) {
                red += 1;
            }
        }
    }
    if let Some(opp) = cx.player(0) {
        let creatures_filter = crate::card::Filter::of(vec![
            crate::card::Pred::Type { t: CardType::Creature },
            crate::card::Pred::Controller { who: "you".into() },
        ]);
        cx.run_on(
            game,
            d,
            &[EffectDef::SacrificeEffect { filter: creatures_filter, amount: crate::card::Amount::Fixed(black) }],
            vec![Target::Player(opp)],
        );
        if d.stopped() {
            return None;
        }
        let lands_filter = crate::card::Filter::of(vec![
            crate::card::Pred::Type { t: CardType::Land },
            crate::card::Pred::Controller { who: "you".into() },
        ]);
        cx.run_on(
            game,
            d,
            &[EffectDef::SacrificeEffect { filter: lands_filter, amount: crate::card::Amount::Fixed(red) }],
            vec![Target::Player(opp)],
        );
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
