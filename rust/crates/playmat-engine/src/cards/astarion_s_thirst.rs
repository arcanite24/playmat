//! Astarion's Thirst: "Exile target creature. Put X +1/+1 counters on a commander creature you control, where X is the
//! power of the creature exiled this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AstarionsThirst.AstarionsThirstEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(creature) = cx.obj(0) else { return Some(()) };
    if game.obj(creature).zone != Zone::Battlefield {
        return Some(());
    }
    let you = cx.controller();
    let power = game.power_toughness(creature).0;
    game.move_to(creature, Zone::Exile);
    if power < 1 {
        return Some(());
    }
    let commanders: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            let o = game.obj(p);
            o.controller == you && o.is_commander && game.has_type(p, CardType::Creature)
        })
        .collect();
    let commander = match commanders.len() {
        0 => return Some(()),
        1 => commanders[0],
        _ => {
            let picked = choose_cards(
                game,
                d,
                you,
                &commanders,
                &commanders,
                1,
                1,
                "Choose a commander creature you control",
            )?;
            let Some(&c) = picked.first() else { return Some(()) };
            c
        }
    };
    add_counters_by(game, commander, "+1/+1", power, Some(you));
    Some(())
}
