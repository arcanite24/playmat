//! Tranquil Frillback: "When Tranquil Frillback enters, you may pay {G} up to three times. When you pay this cost
//! one or more times, choose up to that many:
//! - Destroy target artifact or enchantment.
//! - Exile target player's graveyard.
//! - You gain 4 life."

use super::*;
use crate::card::TargetDef;

pub const HANDLERS: &[Handler] = &[Handler::effect("TranquilFrillback.TranquilFrillbackEffect", apply)
    .filters(&["StaticFilters.FILTER_PERMANENT_ARTIFACT_OR_ENCHANTMENT"])];

/// Prompts the controller to pay `{G}` up to three times, then resolves up to that many distinct modes.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let g_cost = ManaCost::parse("{G}").ok()?;
    let mut paid = 0usize;
    for _ in 0..3 {
        if !choose_use(game, d, you, "Pay {G} for Tranquil Frillback?")? {
            break;
        }
        let before = game.clone();
        if pay_mana(game, d, you, &g_cost) {
            paid += 1;
        } else if d.stopped() {
            return None;
        } else {
            *game = before;
            break;
        }
    }
    if paid == 0 {
        return Some(());
    }
    let m_destroy = "Destroy target artifact or enchantment.".to_string();
    let m_exile = "Exile target player's graveyard.".to_string();
    let m_life = "You gain 4 life.".to_string();
    let done = "Done choosing modes".to_string();
    let mut remaining = vec![m_destroy.clone(), m_exile.clone(), m_life.clone()];
    let mut chosen_modes: Vec<String> = Vec::new();
    for _ in 0..paid {
        let mut choices = remaining.clone();
        choices.push(done.clone());
        let q = Query::Choice { message: "Choose a mode for Tranquil Frillback".into(), choices: choices.clone() };
        let pick = loop {
            match ask(game, d, you, &q) {
                Answer::Text(t) if choices.contains(&t) => break t,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        };
        if pick == done {
            break;
        }
        remaining.retain(|m| m != &pick);
        chosen_modes.push(pick);
    }
    for mode in chosen_modes {
        if mode == m_destroy {
            if let Some(filter) = cx.filters.first() {
                let tdef = TargetDef::TargetPermanent {
                    min: 1,
                    max: 1,
                    filter: filter.clone(),
                    distribute: None,
                    x_count: false,
                    count: None,
                };
                let chosen = choose_target(game, d, you, &tdef, Some(cx.source_id()), &m_destroy, false)?;
                if let Some(Target::Obj(id)) = chosen.first().copied() {
                    if game.obj(id).zone == Zone::Battlefield {
                        destroy(game, id);
                    }
                }
            }
        } else if mode == m_exile {
            let tdef = TargetDef::TargetPlayer { min: 1, max: 1 };
            let chosen = choose_target(game, d, you, &tdef, Some(cx.source_id()), &m_exile, false)?;
            if let Some(Target::Player(p)) = chosen.first().copied() {
                let gy = game.player(p).graveyard.clone();
                for card in gy {
                    if game.obj(card).zone == Zone::Graveyard {
                        game.move_to(card, Zone::Exile);
                    }
                }
            }
        } else if mode == m_life {
            gain_life(game, you, 4);
        }
    }
    Some(())
}
