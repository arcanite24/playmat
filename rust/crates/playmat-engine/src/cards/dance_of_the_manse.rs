//! Dance of the Manse: "Return up to X target artifact and/or non-Aura enchantment cards each with mana value X or
//! less from your graveyard to the battlefield. If X is 6 or more, those permanents are 4/4 creatures in addition to
//! their other types."

use super::*;
use crate::card::{Amount, Duration, PutCards};

pub const HANDLERS: &[Handler] = &[Handler::effect("DanceOfTheManse.DanceOfTheManseEffect", apply)];

/// Return the targeted cards still in the graveyard to the battlefield; if X is 6 or more, make each permanent that
/// entered a 4/4 creature in addition to its other types
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut cards = Vec::new();
    for i in 0..cx.legal.len() {
        for o in cx.objs(i) {
            if game.obj(o).zone == Zone::Graveyard && !cards.contains(&o) {
                cards.push(o);
            }
        }
    }
    if cards.is_empty() {
        return Some(());
    }
    if !put_cards(game, d, you, &cards, PutCards::Battlefield) {
        return None;
    }
    if cx.item.x < 6 {
        return Some(());
    }
    let entered: Vec<Target> =
        cards.into_iter().filter(|c| game.obj(*c).zone == Zone::Battlefield).map(Target::Obj).collect();
    if entered.is_empty() {
        return Some(());
    }
    let add_type = EffectDef::AddCardTypeTargetEffect {
        types: vec![CardType::Creature],
        duration: Duration::WhileOnBattlefield,
    };
    let set_pt = EffectDef::SetBasePowerToughnessTargetEffect {
        power: Amount::Fixed(4),
        toughness: Amount::Fixed(4),
        permanent: true,
    };
    cx.run_on(game, d, &[add_type, set_pt], entered);
    (!d.stopped()).then_some(())
}
