//! Arcane Denial: "Counter target spell. Its controller may draw up to two cards at the beginning of the next turn's
//! upkeep."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ArcaneDenial.ArcaneDenialEffect", apply),
    Handler::effect("ArcaneDenial.UpkeepDrawEffect", upkeep_draw),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let spell = cx.obj(0);
    let spell_controller = spell.map(|s| game.obj(s).controller);
    if let Some(s) = spell {
        cx.run_on(game, d, &[EffectDef::CounterTargetEffect], vec![Target::Obj(s)]);
    }
    if let Some(target_player) = spell_controller {
        let effect: EffectDef = serde_json::from_value(serde_json::json!({
            "class": "CardEffect",
            "handler": "ArcaneDenial.UpkeepDrawEffect",
        }))
        .expect("ArcaneDenial upkeep draw effect");
        let delayed = Delayed {
            rule: "Its controller may draw up to two cards at the beginning of the next turn's upkeep.".into(),
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: vec![effect],
            source_zcc: cx.source.1,
            fixed: Vec::new(),
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        let mut item = StackItem::spell(cx.source_id(), cx.controller());
        item.delayed = Some(Arc::new(delayed));
        item.targets = vec![vec![Target::Player(target_player)]];
        item.target_zcc = vec![vec![0]];
        game.at_next_upkeep.push(item);
    }
    Some(())
}

fn upkeep_draw(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_player) = cx.player(0) else { return Some(()) };
    if choose_use(game, d, target_player, "Draw a card? (up to 2)")? {
        draw(game, target_player, 1);
        if choose_use(game, d, target_player, "Draw another card? (1 remaining)")? {
            draw(game, target_player, 1);
        }
    }
    Some(())
}
