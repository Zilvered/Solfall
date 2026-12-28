use super::*;
use bevy::ui::FocusPolicy;

#[derive(Component, Clone, Copy)]
enum Art {
    Card(usize),
    Output,
    Ingredient(usize),
}

#[derive(Component, Clone, Copy)]
enum Label {
    Card(usize),
    State(usize),
    Range,
    Ready,
    Search,
    Output,
    Stock,
    Materials,
    Need,
    Status,
    Notice,
    Ingredient(usize),
    Cost(usize),
    Max,
    Craft,
    Pin,
    Repeat,
    Location,
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Node {
    Node {
        overflow: Overflow::clip(),
        ..at(x, y, w, h)
    }
}

fn cell(p: &mut ChildSpawnerCommands, [x, y, w, h]: [f32; 4], content: impl Bundle) {
    p.spawn((rect(x, y, w, h), FocusPolicy::Pass))
        .with_child((content, FocusPolicy::Pass));
}

fn button([x, y, w, h]: [f32; 4], action: Action) -> impl Bundle {
    (
        action,
        Button,
        Node {
            border: UiRect::all(Px(2.)),
            justify_content: JustifyContent::Center,
            ..rect(x, y, w, h)
        },
        BorderColor(FRAME),
        BorderRadius::all(Px(6.)),
        BackgroundColor(BAY),
    )
}

fn picture(p: &mut ChildSpawnerCommands, art: Art, x: f32, y: f32, size: f32) {
    p.spawn((
        art,
        Interaction::None,
        rect(x, y, size, size),
        ImageNode::default(),
        FocusPolicy::Pass,
    ));
}

pub(in crate::shift) fn setup(commands: &mut Commands, fonts: &Fonts) {
    commands.spawn((
        Group::Craft, GlobalZIndex(93), FocusPolicy::Block,
        Node {
            display:Display::None, position_type:PositionType::Absolute,
            width:Percent(100.), height:Percent(100.),
            justify_content:JustifyContent::Center, align_items:AlignItems::Center,
            ..default()
        },
        BackgroundColor(Color::srgba_u8(5,14,19,165)),
    )).with_children(|root| {
        root.spawn((Node {width:Px(1240.), height:Px(748.), ..default()}, BackgroundColor(INK)))
        .with_children(|p| {
            let label = |key, size| (key, fonts.label("", size, true, CREAM));
            p.spawn((rect(0.,0.,1240.,4.), BackgroundColor(GOLD)));
            cell(p,[24.,14.,210.,60.], fonts.label("Crafting",40.,true,CREAM));
            for (x,w,action,title) in [
                (224.,194.,Action::Tab(0),"W   Workbench"),
                (428.,194.,Action::Tab(1),"M   Mechanical"),
                (632.,206.,Action::Tab(2),"G   Engineering"),
                (850.,190.,Action::Pack,"Tab    Field pack"),
                (1052.,164.,Action::Close,"Esc    Close"),
            ] {
                p.spawn(button([x,18.,w,54.], action)).with_child(fonts.label(title,22.,true,CREAM));
            }
            p.spawn(button([24.,96.,394.,48.],Action::Search)).with_child(label(Label::Search,20.));
            p.spawn(button([428.,96.,96.,48.],Action::Clear)).with_child(fonts.label("Clear",20.,true,CREAM));
            p.spawn(button([534.,96.,196.,48.],Action::Ready)).with_child(label(Label::Ready,20.));
            for n in 0..VISIBLE {
                let x = 24. + (n%2) as f32 * 358.;
                let y = 155. + (n/2) as f32 * 89.;
                p.spawn(button([x,y,348.,81.], Action::Select(n))).with_children(|p| {
                    picture(p, Art::Card(n), 7., 6., 65.);
                    cell(p,[89.,6.,219.,35.], label(Label::Card(n),22.));
                    cell(p,[89.,39.,238.,34.], label(Label::State(n),19.));
                    cell(p,[312.,8.,30.,29.],fonts.label(&((n+1)%10).to_string(),20.,true,GOLD));
                });
            }
            p.spawn(button([24.,607.,65.,46.], Action::Scroll(-1))).with_child(fonts.label("↑",24.,true,CREAM));
            p.spawn(centered(92.,607.,570.,46.)).with_child(label(Label::Range,20.));
            p.spawn(button([665.,607.,65.,46.], Action::Scroll(1))).with_child(fonts.label("↓",24.,true,CREAM));
            p.spawn((rect(752.,100.,464.,553.),BackgroundColor(rgb(0x0a151e)))).with_children(|p| {
                picture(p, Art::Output, 18.,18.,102.);
                cell(p,[136.,14.,312.,62.], label(Label::Output,29.));
                cell(p,[136.,78.,300.,33.], label(Label::Stock,20.));
                cell(p,[22.,135.,272.,28.], label(Label::Materials,18.));
                cell(p,[314.,135.,140.,28.], label(Label::Need,18.));
                for n in 0..4 {
                    let y = 172. + n as f32 * 48.;
                    picture(p,Art::Ingredient(n),22.,y,42.);
                    cell(p,[75.,y,230.,42.],label(Label::Ingredient(n),21.));
                    cell(p,[314.,y,141.,42.],label(Label::Cost(n),21.));
                }
                cell(p,[22.,365.,421.,54.],label(Label::Status,20.));
                for (x,y,w,h,action,name) in [
                    (22.,427.,239.,55.,Action::Craft,Label::Craft),
                    (270.,427.,172.,55.,Action::Max,Label::Max),
                    (22.,495.,239.,41.,Action::Repeat,Label::Repeat),
                    (270.,495.,172.,41.,Action::Pin,Label::Pin),
                ] {
                    p.spawn(button([x,y,w,h],action)).with_child(label(name,20.));
                }
            });
            cell(p,[24.,671.,701.,32.],label(Label::Notice,20.));
            cell(p,[772.,671.,438.,32.],label(Label::Location,20.));
            cell(p,[24.,707.,1180.,29.],fonts.label(
                "Select to inspect    /    Enter   Craft    /    Shift + click Craft   One stack or less    /    1–0   Quick craft    /    P   Pin",19.,false,MUTED));
        });
    });
}

#[derive(bevy::ecs::system::SystemParam)]
pub(in crate::shift) struct Controls<'w, 's> {
    tip: ResMut<'w, pack::tooltip::Tip>,
    buttons: Query<
        'w,
        's,
        (
            &'static Action,
            &'static Interaction,
            &'static mut BorderColor,
            &'static mut BackgroundColor,
            &'static mut Node,
        ),
    >,
    labels: Query<'w, 's, (&'static Label, &'static mut Text, &'static mut TextColor)>,
    art: Query<'w, 's, (&'static Art, &'static Interaction, &'static mut ImageNode)>,
}

pub(in crate::shift) struct RecipeView {
    stamp: (u64, Vec3),
    bench: Option<StationKind>,
    selected: Result<u32, String>,
}

pub(in crate::shift) fn refresh(
    session: Res<Session>,
    mut field: ResMut<Field>,
    player: Res<crate::Player>,
    mut cache: ResMut<HudIcons>,
    mut images: Option<ResMut<Assets<Image>>>,
    mut ui: Controls,
    mut last: Local<Option<RecipeView>>,
) {
    if !session.pack || session.paused || !field.crafting.open {
        *last = None;
        return;
    }
    // Station poses cannot change during crafting. Recheck when opening,
    // after a state change, or if the player is still settling on a slope.
    let feet = player.motion.feet;
    // A bench or pack link can open after this frame's crafting input.
    if field.works.factory.is_demo() {
        field.filter_recipes(feet);
    }
    let f = &*field;
    let m = &f.crafting;
    let choice = m.selected();
    let recipe = choice.unwrap_or(Recipe::Pick);
    let output = recipe.output();
    let count = m.recipes().len();
    let stamp = (f.revision, feet);
    let changed = last.as_ref().is_none_or(|view| view.stamp != stamp);
    if changed {
        *last = None;
    }
    let view = last.get_or_insert_with(|| {
        let bench = f.nearby_bench(feet, BENCHES[m.tab]);
        let selected = choice
            .ok_or_else(|| "No matching recipe".to_string())
            .and_then(|r| available(f, r, bench));
        RecipeView {
            stamp,
            bench,
            selected,
        }
    });
    let bench = view.bench;
    let selected = &view.selected;
    for (&a, hover, mut border, mut fill, mut node) in &mut ui.buttons {
        let hidden = match a {
            Action::Select(n) => m.card(n).is_none(),
            Action::Scroll(_) => count <= VISIBLE,
            Action::Pin | Action::Craft | Action::Max => choice.is_none(),
            _ => false,
        };
        if changed {
            node.display = if hidden { Display::None } else { Display::Flex };
        }
        if hidden {
            continue;
        }
        let active = match a {
            Action::Tab(tab) => tab == m.tab,
            Action::Select(n) => choice.is_some() && n + m.first == m.cursor,
            Action::Search => m.typing,
            Action::Ready => m.ready,
            Action::Pin => f.pack.layout.pinned == Some(recipe),
            _ => false,
        };
        if *hover != Interaction::None {
            match a {
                Action::Select(n) => {
                    if let Some(r) = m.card(n) {
                        let i = r.output().0;
                        ui.tip.set(
                            i.name(),
                            format!(
                                "{} in pack   ·   Select to see ingredients",
                                f.works.factory.inventory.get(i)
                            ),
                        );
                    }
                }
                Action::Craft => {
                    if let Ok(n) = selected {
                        let amount = (*n).min(pack::layout::limit(output.0) / output.1) * output.1;
                        ui.tip.set(
                            output.0.name(),
                            format!("Click for {}   ·   Shift-click for {amount}", output.1),
                        );
                    }
                }
                Action::Max => ui.tip.set(
                    "Craft all",
                    "Spend all available ingredients on this recipe",
                ),
                _ => {}
            }
        }
        let (edge, bg) = if active {
            (GOLD, rgb(0x49391e))
        } else if a == Action::Craft && selected.is_ok() {
            (
                GOLD,
                if *hover == Interaction::None {
                    GOLD
                } else {
                    rgb(0xffdc8d)
                },
            )
        } else if *hover != Interaction::None {
            (TEAL, rgb(0x274651))
        } else {
            (FRAME, rgb(0x1a313b))
        };
        if border.0 != edge {
            border.0 = edge;
        }
        if fill.0 != bg {
            fill.0 = bg;
        }
    }
    let bag = &f.works.factory.inventory;
    for (&art, hover, mut image) in &mut ui.art {
        let item = match art {
            Art::Output => choice.map(|r| r.output().0),
            Art::Card(n) => m.card(n).map(|r| r.output().0),
            Art::Ingredient(n) => choice.and_then(|r| r.inputs().get(n).map(|entry| entry.0)),
        };
        if *hover != Interaction::None
            && let Some(item) = item
        {
            ui.tip.set(
                item.name(),
                format!(
                    "{} in pack   ·   {} available",
                    bag.get(item),
                    f.spendable(item)
                ),
            );
        }
        if !changed {
            continue;
        }
        if let (Some(item), Some(images)) = (item, images.as_deref_mut()) {
            image.image = cache.load(images, item).clone();
            image.color = Color::WHITE;
        } else {
            image.color = Color::NONE;
        }
    }
    if !changed {
        return;
    }
    for (&label, mut text, mut color) in &mut ui.labels {
        let empty = || (String::new(), MUTED);
        let (line, tint) = match label {
            Label::Search => (
                if m.typing {
                    format!("{}|", m.query)
                } else if m.query.is_empty() {
                    "Ctrl + F    Search recipes".into()
                } else {
                    m.query.clone()
                },
                if m.typing { GOLD } else { CREAM },
            ),
            Label::Ready => (
                if m.ready {
                    "Craftable only"
                } else {
                    "All recipes"
                }
                .into(),
                if m.ready { GOLD } else { CREAM },
            ),
            Label::Range if count == 0 => (
                "No matches   ·   Clear filters to see all recipes".into(),
                GOLD,
            ),
            Label::Range if count > VISIBLE => (
                format!(
                    "{}–{} of {count}   ·   Scroll to browse",
                    m.first + 1,
                    (m.first + VISIBLE).min(count)
                ),
                MUTED,
            ),
            Label::Range => (format!("{count} recipes"), MUTED),
            Label::Card(n) => m
                .card(n)
                .map_or_else(empty, |r| (r.output().0.name().into(), CREAM)),
            Label::State(n) => m.card(n).map_or_else(empty, |r| {
                if r.unlock()
                    .is_some_and(|study| !f.works.factory.progress.researched(study))
                {
                    return ("Research needed".into(), MUTED);
                }
                match available(f, r, bench) {
                    Ok(count) => (format!("Can make {}", count * r.output().1), TEAL),
                    Err(_)
                        if r.bench()
                            .is_some_and(|tier| !bench.is_some_and(|b| b.supports_bench(tier))) =>
                    {
                        (r.bench().unwrap().name().into(), MUTED)
                    }
                    Err(_)
                        if bag.has(r.inputs(), 1)
                            && f.locked_ingredient(r.inputs(), 1).is_some() =>
                    {
                        ("Locked supplies".into(), GOLD)
                    }
                    Err(_) => ("Missing materials".into(), BAD),
                }
            }),
            Label::Repeat => (
                "Space    Repeat last".into(),
                if f.pack.previous.is_some() {
                    CREAM
                } else {
                    FRAME
                },
            ),
            Label::Location => {
                let kind = BENCHES[m.tab];
                if bench.is_some() {
                    (format!("{} in reach", kind.name()), TEAL)
                } else {
                    (format!("{} out of reach", kind.name()), MUTED)
                }
            }
            Label::Output if count == 0 => ("No matches".into(), GOLD),
            Label::Output if choice.is_none() => ("Select a recipe".into(), GOLD),
            Label::Notice if choice.is_none() && !f.message.is_empty() => (f.message.clone(), GOLD),
            _ if choice.is_none() => empty(),
            Label::Materials => ("MATERIALS".into(), MUTED),
            Label::Need => ("FREE / NEED".into(), MUTED),
            Label::Output => (output.0.name().into(), GOLD),
            Label::Stock => (
                format!("Makes {}    /    {} in pack", output.1, bag.get(output.0)),
                MUTED,
            ),
            Label::Ingredient(n) => recipe
                .inputs()
                .get(n)
                .map_or_else(empty, |(i, _)| (i.name().into(), CREAM)),
            Label::Cost(n) => recipe.inputs().get(n).map_or_else(empty, |&(i, q)| {
                let n = f.spendable(i);
                (format!("{n}  /  {q}"), if n >= q { TEAL } else { BAD })
            }),
            Label::Status => match selected {
                Ok(n) => (format!("Ready    ·    {} possible", n * output.1), TEAL),
                Err(text) => (text.clone(), BAD),
            },
            Label::Max => (
                format!(
                    "All    × {}",
                    selected.as_ref().copied().unwrap_or(0) * output.1
                ),
                if selected.is_ok() { GOLD } else { MUTED },
            ),
            Label::Craft => (
                format!("Enter    Craft × {}", output.1),
                if selected.is_ok() { INK } else { MUTED },
            ),
            Label::Pin => (
                if f.pack.layout.pinned == Some(recipe) {
                    "P    Unpin"
                } else {
                    "P    Pin recipe"
                }
                .into(),
                CREAM,
            ),
            Label::Notice
                if !f.message.is_empty() && selected.as_ref().err() != Some(&f.message) =>
            {
                (f.message.clone(), GOLD)
            }
            Label::Notice
                if bag.has(recipe.inputs(), 1)
                    && let Some(i) = f.locked_ingredient(recipe.inputs(), 1) =>
            {
                (
                    format!(
                        "{} {} locked   ·   Only unlocked supplies can be used",
                        f.pack.layout.locked_count(i),
                        i.name()
                    ),
                    GOLD,
                )
            }
            Label::Notice => (
                f.pack.previous.map_or_else(
                    || "Select a recipe to see what you need.".into(),
                    |r| format!("Last made    ·    {}", r.output().0.name()),
                ),
                MUTED,
            ),
        };
        text.0 = line;
        color.0 = tint;
    }
}
