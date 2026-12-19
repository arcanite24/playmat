//! Quest for the Holy Relic: "Remove five quest counters from Quest for the Holy Relic and sacrifice it: Search your
//! library for an Equipment card, put it onto the battlefield, and attach it to a creature you control. Then shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("QuestForTheHolyRelic.QuestForTheHolyRelicEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let filter = serde_json::from_value::<Filter>(serde_json::json!([{"p": "subtype", "s": "Equipment"}])).ok()?;
    let chosen = search_library(game, d, you, &filter, 0, 1, cx.source_id())?;
    if let Some(&card) = chosen.first() {
        if game.obj(card).zone == Zone::Library {
            enter_battlefield(game, d, card, you, false);
            if game.obj(card).zone == Zone::Battlefield && !game.has_type(card, CardType::Creature) {
                let creatures: Vec<ObjId> = game
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&p| game.obj(p).controller == you && game.has_type(p, CardType::Creature))
                    .collect();
                if !creatures.is_empty() {
                    let picked = choose_cards(game, d, you, &creatures, &creatures, 1, 1, "creature you control")?;
                    if let Some(&creature) = picked.first() {
                        if game.obj(creature).zone == Zone::Battlefield && game.obj(card).zone == Zone::Battlefield {
                            let zcc = game.obj(creature).zcc;
                            game.attach_to(card, creature, zcc);
                        }
                    }
                }
            }
        }
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
