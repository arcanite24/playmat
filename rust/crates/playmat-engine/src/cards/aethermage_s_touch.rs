//! Aethermage's Touch: "Reveal the top four cards of your library. You may put a creature card from among them onto
//! the battlefield. It gains 'At the beginning of your end step, return this creature to its owner's hand.' Then put
//! the rest of the cards revealed this way on the bottom of your library in any order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AethermagesTouch.AethermagesTouchEffect", apply)];

/// Reveals the top four cards of your library, optionally puts a creature card among them onto the battlefield with
/// a permanent end-step self-bounce trigger, and puts the rest on the bottom of your library in any order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let top: Vec<ObjId> = game.player(you).library.iter().take(4).copied().collect();
    if top.is_empty() {
        return Some(());
    }
    let revealed_cards: Vec<(ObjId, Zone)> = top.iter().map(|&c| (c, Zone::Library)).collect();
    game.revealed.push(crate::state::Revealed {
        source: cx.source_id(),
        zcc: cx.source.1,
        paren: false,
        cards: revealed_cards,
    });

    let creatures: Vec<ObjId> = top.iter().copied().filter(|&c| game.has_type(c, CardType::Creature)).collect();
    let mut moved: Option<ObjId> = None;
    if !creatures.is_empty() {
        let rule = item_rule(game, cx.item);
        let picked = choose_cards_with(game, d, you, &top, &creatures, 1, 1, &rule, true)?;
        if let Some(&card) = picked.first() {
            if !put_cards(game, d, you, &[card], crate::card::PutCards::Battlefield) {
                return None;
            }
            if game.obj(card).zone == Zone::Battlefield {
                let ability = AbilityDef::TriggeredAbility {
                    on: Trigger::StepBegins {
                        step: "end".into(),
                        who: "you".into(),
                        graveyard: false,
                        suspended: false,
                        command: false,
                    },
                    effects: vec![EffectDef::ReturnToHandSourceEffect { battlefield_only: true }],
                    targets: Vec::new(),
                    optional: false,
                    condition: None,
                    trigger_condition: None,
                    set_target_pointer: false,
                    set_target_pointer_player: false,
                    limit_per_turn: None,
                    once_each_turn: false,
                    modes: Vec::new(),
                    mode_count: None,
                    that_player_controls: false,
                    that_player_name: None,
                    that_player_owned: false,
                    check: None,
                    rule: "At the beginning of your end step, return {this} to its owner's hand.".into(),
                };
                let zcc = game.obj(card).zcc;
                Arc::make_mut(&mut game.grants).push(Grant {
                    target: card,
                    zcc,
                    ability,
                    until_end_of_turn: false,
                    until_turn_of: None,
                });
            }
            moved = Some(card);
        }
    }

    let rest: Vec<ObjId> = top
        .into_iter()
        .filter(|&c| Some(c) != moved && game.obj(c).zone == Zone::Library)
        .collect();
    if !put_on_library(game, d, you, &rest, false, true) {
        return None;
    }
    Some(())
}
