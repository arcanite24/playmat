//! Argent Sphinx: "Metalcraft - {U}: Exile this creature. Return it to the battlefield under your control at the
//! beginning of the next end step. Activate only if you control three or more artifacts."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ArgentSphinx.ArgentSphinxEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    game.move_to(src, Zone::Exile);
    if game.obj(src).zone == Zone::Exile {
        let zcc = game.obj(src).zcc;
        let delayed = Delayed {
            rule: "Return it to the battlefield under your control at the beginning of the next end step.".into(),
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: vec![EffectDef::ReturnFromGraveyardToBattlefieldTargetEffect {
                tapped: false,
                owner: false,
                from_exile: true,
                transformed: false,
                counters: None,
                attacking: false,
            }],
            source_zcc: cx.source.1,
            fixed: vec![(src, zcc)],
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.at_next_end_step
            .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, cx.controller()) });
    }
    Some(())
}
