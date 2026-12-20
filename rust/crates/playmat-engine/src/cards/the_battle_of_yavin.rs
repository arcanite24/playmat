//! The Battle of Yavin: "For each nonland permanent target opponent controls, that player sacrifices it unless they
//! pay X life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TheBattleOfYavin.TheBattleOfYavinEffect", apply)];

/// For each nonland permanent the target opponent controls, asks whether to pay X life (tracking cumulative life
/// committed against current life); loses the total life paid, then sacrifices the declined permanents.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else {
        return Some(());
    };
    let amount = cx.item.x;
    if amount <= 0 {
        return Some(());
    }
    let permanents: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.obj(o).controller == opp && !game.has_type(o, CardType::Land))
        .collect();
    let mut life_paid = 0i32;
    let player_life = game.player(opp).life;
    let mut sacrifices: Vec<ObjId> = Vec::new();
    for perm in permanents {
        let name = game.obj(perm).name().to_string();
        let can_pay = player_life - amount - life_paid >= 0;
        let pay = if can_pay {
            let message = format!("Pay {amount} life? If you don't, {name} will be sacrificed.");
            choose_use(game, d, opp, &message)?
        } else {
            false
        };
        if pay {
            if log::kept(game) {
                let line = format!("{} pays {amount} life. They will not sacrifice {name}", log::player(opp));
                log::inform(game, line);
            }
            life_paid += amount;
        } else {
            if log::kept(game) {
                let line = format!("{} will sacrifice {name}", log::player(opp));
                log::inform(game, line);
            }
            sacrifices.push(perm);
        }
    }
    if life_paid > 0 {
        lose_life(game, opp, life_paid);
    }
    for perm in sacrifices {
        if game.obj(perm).zone == Zone::Battlefield {
            sacrifice(game, perm);
        }
    }
    Some(())
}
