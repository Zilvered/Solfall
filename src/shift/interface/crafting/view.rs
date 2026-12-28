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
    Page,
    Output,
    Stock,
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
                (235.,190.,Action::Hand,"H    Hand tools"),
                (437.,199.,Action::Bench,"W    Workbench"),
                (850.,190.,Action::Pack,"Tab    Field pack"),
                (1052.,164.,Action::Close,"Esc    Close"),
            ] {
                p.spawn(button([x,18.,w,54.], action)).with_child(fonts.label(title,22.,true,CREAM));
            }
            for n in 0..PAGE {
                let x = 24. + (n%2) as f32 * 358.;
                let y = 100. + (n/2) as f32 * 100.;
                p.spawn(button([x,y,348.,90.], Action::Select(n))).with_children(|p| {
                    picture(p, Art::Card(n), 8., 8., 70.);
                    cell(p,[89.,6.,219.,35.], label(Label::Card(n),22.));
                    cell(p,[89.,43.,233.,34.], label(Label::State(n),19.));
                    cell(p,[312.,8.,30.,29.],fonts.label(&((n+1)%10).to_string(),20.,true,GOLD));
                });
            }
            p.spawn(button([24.,607.,123.,46.],Action::Back)).with_child(fonts.label("[   Back",20.,true,CREAM));
            p.spawn(button([607.,607.,123.,46.],Action::Next)).with_child(fonts.label("Next   ]",20.,true,CREAM));
            p.spawn(centered(150.,607.,450.,46.)).with_child(label(Label::Page,19.));
            p.spawn((rect(752.,100.,464.,553.),BackgroundColor(rgb(0x0a151e)))).with_children(|p| {
                picture(p, Art::Output, 18.,18.,102.);
                cell(p,[136.,14.,312.,62.], label(Label::Output,29.));
                cell(p,[136.,78.,300.,33.], label(Label::Stock,20.));
                cell(p,[22.,135.,272.,28.], fonts.label("MATERIALS",18.,true,MUTED));
                cell(p,[314.,135.,140.,28.], fonts.label("FREE / NEED",18.,true,MUTED));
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
                "Click a recipe to inspect    /    Enter   Craft    /    1–0   Quick craft    /    Shift   Max    /    P   Pin recipe",19.,false,MUTED));
        });
    });
}

fn available(f: &Field, recipe: Recipe, bench: bool) -> Result<u32, String> {
    if !recipe.by_hand() && !bench {
        return Err("Move closer to a workbench".into());
    }
    f.craft_limit(recipe)
}

#[derive(bevy::ecs::system::SystemParam)]
pub(in crate::shift) struct Controls<'w, 's> {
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
    art: Query<'w, 's, (&'static Art, &'static mut ImageNode)>,
}

pub(in crate::shift) fn refresh(
    session: Res<Session>,
    field: Res<Field>,
    player: Res<crate::Player>,
    mut cache: ResMut<HudIcons>,
    mut images: Option<ResMut<Assets<Image>>>,
    mut ui: Controls,
    mut last: Local<Option<(u64, Vec3, bool)>>,
) {
    let f = &*field;
    let m = &f.crafting;
    if !session.pack || session.paused || !m.open {
        *last = None;
        return;
    }
    // Station poses cannot change during crafting. Recheck when opening,
    // after a state change, or if the player is still settling on a slope.
    let feet = player.motion.feet;
    let bench = match *last {
        Some((revision, pos, nearby)) if revision == f.revision && pos == feet => nearby,
        _ => f.near_bench(feet),
    };
    let recipe = m.selected();
    let output = recipe.output();
    let pages = m.recipes().len().div_ceil(PAGE);
    let stamp = (f.revision, feet, bench);
    let changed = *last != Some(stamp);
    let selected = available(f, recipe, bench);
    for (&a, hover, mut border, mut fill, mut node) in &mut ui.buttons {
        let hidden = match a {
            Action::Select(n) => m.card(n).is_none(),
            Action::Back | Action::Next => pages < 2,
            _ => false,
        };
        if changed {
            node.display = if hidden { Display::None } else { Display::Flex };
        }
        if hidden {
            continue;
        }
        let active = match a {
            Action::Hand => !m.bench,
            Action::Bench => m.bench,
            Action::Select(n) => n == m.cursor % PAGE,
            Action::Pin => f.pack.layout.pinned == Some(recipe),
            _ => false,
        };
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
    if !changed {
        return;
    }
    *last = Some(stamp);
    let bag = &f.works.factory.inventory;
    for (&art, mut image) in &mut ui.art {
        let item = match art {
            Art::Output => Some(output.0),
            Art::Card(n) => m.card(n).map(|r| r.output().0),
            Art::Ingredient(n) => recipe.inputs().get(n).map(|entry| entry.0),
        };
        if let (Some(item), Some(images)) = (item, images.as_deref_mut()) {
            image.image = cache.load(images, item).clone();
            image.color = Color::WHITE;
        } else {
            image.color = Color::NONE;
        }
    }
    for (&label, mut text, mut color) in &mut ui.labels {
        let empty = || (String::new(), MUTED);
        let (line, tint) = match label {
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
                    Err(_) if m.bench && !bench => ("Workbench needed".into(), MUTED),
                    Err(_)
                        if bag.has(r.inputs(), 1)
                            && f.locked_ingredient(r.inputs(), 1).is_some() =>
                    {
                        ("Locked supplies".into(), GOLD)
                    }
                    Err(_) => ("Missing materials".into(), BAD),
                }
            }),
            Label::Page => (
                if pages > 1 {
                    format!("Page {} / {pages}", m.page() + 1)
                } else {
                    format!("{} hand recipes", m.recipes().len())
                },
                MUTED,
            ),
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
            Label::Status => match &selected {
                Ok(n) => (format!("Ready    ·    {} possible", n * output.1), TEAL),
                Err(text) => (text.clone(), BAD),
            },
            Label::Max => (
                format!(
                    "Max    × {}",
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
            Label::Repeat => (
                "Space    Repeat last".into(),
                if f.pack.previous.is_some() {
                    CREAM
                } else {
                    FRAME
                },
            ),
            Label::Location if bench => ("Workbench in reach".into(), TEAL),
            Label::Location
                if m.bench
                    && f.works
                        .factory
                        .stations
                        .values()
                        .any(|s| s.kind == StationKind::Workbench) =>
            {
                ("Return to your workbench".into(), MUTED)
            }
            Label::Location if m.bench => ("B then 1   ·   Place a workbench".into(), MUTED),
            Label::Location => ("Hand tools can be made anywhere".into(), MUTED),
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
