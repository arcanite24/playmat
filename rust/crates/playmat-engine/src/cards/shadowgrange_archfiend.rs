//! Shadowgrange Archfiend: "When Shadowgrange Archfiend enters, each opponent sacrifices a creature with the
//! greatest power among creatures they control. You gain life equal to the greatest power among creatures sacrificed
//! this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ShadowgrangeArchfiend.ShadowgrangeArchfiendEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let rule = item_rule(game, cx.item);
    let mut to_sac: Vec<ObjId> = Vec::new();
    for offset in 1..seats {
        let opp = (you + offset) % seats;
        if game.player(opp).lost {
            continue;
        }
        let mut greatest = i32::MIN;
        let mut tied: Vec<ObjId> = Vec::new();
        for id in game.battlefield.iter().copied() {
            if game.obj(id).controller != opp || !game.has_type(id, CardType::Creature) {
                continue;
            }
            let power = game.power_toughness(id).0;
            if power > greatest {
                greatest = power;
                tied.clear();
                tied.push(id);
            } else if power == greatest {
                tied.push(id);
            }
        }
        if tied.len() == 1 {
            to_sac.push(tied[0]);
        } else if tied.len() > 1 {
            let chosen = choose_cards(game, d, opp, &tied, &tied, 1, 1, &rule)?;
            to_sac.extend(chosen);
        }
    }

    let mut greatest_sacked = i32::MIN;
    for id in to_sac {
        if game.obj(id).zone != Zone::Battlefield {
            continue;
        }
        let power = game.power_toughness(id).0;
        sacrifice(game, id);
        if game.obj(id).zone != Zone::Battlefield && power > greatest_sacked {
            greatest_sacked = power;
        }
    }
    if greatest_sacked > 0 {
        gain_life(game, you, greatest_sacked);
    }
    Some(())
}
