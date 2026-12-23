//! Daretti, Scrap Savant: "-2: Sacrifice an artifact. If you do, return target artifact card from your graveyard to
//! the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("DarettiScrapSavant.DarettiSacrificeEffect", apply),
    Handler::trigger(
        "DarettiScrapSavantEmblem.DarettiScrapSavantTriggeredAbility",
        "new PutIntoGraveFromBattlefieldAllTriggeredAbility(new DarettiScrapSavantEffect(), false, StaticFilters.FILTER_PERMANENT_ARTIFACT, SetTargetPointer.CARD, true)",
        owned_artifact_died,
    ),
    Handler::effect("DarettiScrapSavantEmblem.DarettiScrapSavantEffect", emblem_delay),
];

fn owned_artifact_died(game: &Game, item: &StackItem) -> bool {
    let Some(Target::Obj(id)) = item.targets.first().and_then(|v| v.first()) else {
        return false;
    };
    let o = game.obj(*id);
    !o.token && o.owner == item.controller
}

fn emblem_delay(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let delayed = Delayed {
        rule: "return that card to the battlefield at the beginning of the next end step".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::ReturnFromGraveyardToBattlefieldTargetEffect {
            tapped: false,
            owner: true,
            from_exile: false,
            transformed: false,
            counters: None,
            attacking: false,
        }],
        source_zcc: cx.source.1,
        fixed: vec![(card, game.obj(card).zcc)],
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), cx.controller()) });
    Some(())
}

/// Has the controller sacrifice an artifact; if they do, returns the targeted artifact card from their graveyard to
/// the battlefield under their control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let artifacts: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            !o.phased_out && o.controller == you && game.has_type(id, CardType::Artifact)
        })
        .collect();
    if artifacts.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &artifacts, &artifacts, 1, 1, &rule)?;
    let Some(&artifact) = chosen.first() else { return Some(()) };
    sacrifice(game, artifact);
    if game.obj(artifact).zone == Zone::Battlefield {
        return Some(());
    }
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone == Zone::Graveyard {
        put_onto_battlefield(game, d, card, you);
    }
    Some(())
}
