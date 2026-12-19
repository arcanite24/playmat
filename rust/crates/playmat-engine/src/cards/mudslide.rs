//! Mudslide: "Creatures without flying don't untap during their controllers' untap steps. At the beginning of each
//! player's upkeep, that player may choose any number of tapped creatures without flying they control and pay {2} for
//! each creature chosen this way. If the player does, untap those creatures."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::effect("Mudslide.MudslideEffect", apply)];

/// Repeats letting the upkeep player choose to pay {2} to untap a tapped creature without flying they control until
/// they decline, fail to pay, or have none left. Does not roll back tapped lands if unpaid.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0).or(game.active) else {
        return Some(());
    };
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let cost = ManaCost { generic: 2, text: "{2}".into(), ..ManaCost::default() };
    let msg = "Pay {2} and untap a tapped creature without flying under your control?";
    while !game.player(player).lost {
        let tapped: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&o| {
                game.obj(o).controller == player
                    && game.has_type(o, CardType::Creature)
                    && game.obj(o).tapped
                    && !game.has_ability(o, &AbilityDef::FlyingAbility)
            })
            .collect();
        if tapped.is_empty() || !choose_use(game, d, player, msg)? {
            break;
        }
        let chosen = choose_cards(game, d, player, &tapped, &tapped, 1, 1, &item_rule(game, cx.item))?;
        let Some(&creature) = chosen.first() else {
            break;
        };
        if game.obj(creature).zone != Zone::Battlefield {
            break;
        }
        if !pay_mana(game, d, player, &cost) {
            if d.stopped() {
                return None;
            }
            break;
        }
        untap_permanent(game, creature);
    }
    Some(())
}
