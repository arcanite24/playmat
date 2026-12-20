//! Show of Dominance: "Put four +1/+1 counters on the creature with the highest power. If two or more creatures are
//! tied for the greatest power, you choose one of them. That creature gains trample until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ShowOfDominance.ShowOfDominanceEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let mut highest = i32::MIN;
    let mut tied = Vec::new();
    for id in game.battlefield.iter().copied().collect::<Vec<_>>() {
        if !game.has_type(id, CardType::Creature) {
            continue;
        }
        let power = game.power_toughness(id).0;
        if power > highest {
            highest = power;
            tied.clear();
            tied.push(id);
        } else if power == highest {
            tied.push(id);
        }
    }
    if tied.is_empty() {
        return Some(());
    }
    let you = cx.controller();
    let selected = if tied.len() == 1 {
        tied[0]
    } else {
        let chosen = choose_cards(game, d, you, &tied, &tied, 1, 1, "")?;
        match chosen.first() {
            Some(&id) => id,
            None => return Some(()),
        }
    };
    if game.obj(selected).zone == Zone::Battlefield {
        add_counters_by(game, selected, "+1/+1", 4, Some(you));
        grant(game, selected, &AbilityDef::TrampleAbility);
    }
    Some(())
}
