//! Operator actions cross the same reach and clearance checks as field shortcuts.
use super::{Area, Field, Plant, Player, Target, Valley, blocks_spawn, ground};
use bevy::prelude::*;
use solfall::console_view::{ConsoleView, Intent};
use solfall::sound::Cue;
use solfall_console::{
    Action, research::Command as Research, routing::Command as Route, station::Command as Station,
};
use solfall_sim::{Id, Item, StationKind};

impl Field {
    // The Research tab and the inventory grid draw from the same unlocked stacks.
    fn load_samples(&mut self, id: Id, single: Option<Item>) -> Result<(), String> {
        use solfall_console::inventory::{Command, Quantity};
        let f = &mut self.works.factory;
        let bench = f
            .stations
            .get(&id)
            .filter(|s| s.kind == StationKind::ResearchBench)
            .ok_or("Research bench required")?;
        if let Some(item) = single {
            let command = Command::Insert {
                port: bench.into(),
                item,
                quantity: Quantity::One,
            };
            self.pack.inventory_action(f, command)
        } else {
            self.pack.feed_machine(f, id)
        }
    }

    pub(in crate::shift) fn operate_console(
        &mut self,
        view: &mut ConsoleView,
        keys: &ButtonInput<KeyCode>,
        player: &Player,
        valley: &Valley,
        plant: &mut Plant,
        buildings: &crate::building::Buildings,
    ) -> bool {
        let area = Area {
            feet: player.motion.feet,
            ground: &|p| buildings.support_height(p, ground(p)),
            blocked: &|b| blocks_spawn(b) || buildings.intersects(b),
        };
        let request = view
            .custom_station_id()
            .and_then(|_| self.pack.request.take());
        let check = |key| self.quote_line(valley, area, key).map(|_| ());
        if !view.is_open() {
            if self.build.active() || self.workshop.placing || !keys.just_pressed(KeyCode::KeyI) {
                return false;
            }
            let Target::Station(id) = self.target else {
                return false;
            };
            let result = if let Some(from) = self.workshop.source {
                view.open_route(&self.works.factory, from, id)
            } else if !self.works.reachable(area.feet, id) {
                Err("Move closer to the station".into())
            } else {
                view.open(&self.works.factory, id)
            };
            if let Err(reason) = result {
                self.tell(Err(reason));
                return true;
            }
            // Show obstructions on the first frame without consuming Enter.
            if self.workshop.source.is_some() {
                view.input_with(&self.works.factory, &ButtonInput::default(), check);
            }
            if let Some(machine) = view.custom_station_id() {
                self.pack.focus_input(&self.works.factory, machine);
            }
            self.cancel_tool();
            self.cue = Some(Cue::Button);
            self.action = None;
            self.message.clear();
            self.revision += 1;
            plant.preview_link(None);
            return true;
        }
        let intent = if view.custom_station_id().is_some() {
            view.station_input(&self.works.factory, request, check)
        } else {
            view.input_with(&self.works.factory, keys, check)
        };
        match intent {
            None => return true,
            Some(Intent::Close) => self.cue = Some(Cue::Button),
            Some(Intent::PickDestination(id)) => {
                self.workshop.source = Some(id);
                self.note("Aim at a destination and press I to inspect".into());
            }
            Some(Intent::WorkshopBatch(id)) => {
                let result = if self.works.reachable(area.feet, id) {
                    self.load_batch(id)
                } else {
                    Err("Move closer to the station".into())
                };
                if result.is_ok() {
                    self.works.sync(plant);
                }
                self.cue = Some(if result.is_ok() {
                    Cue::Resolve
                } else {
                    Cue::Reject
                });
                view.inform(result.unwrap_or_else(|reason| reason));
            }
            Some(Intent::Execute(action)) => {
                let mut receipt = String::new();
                let result = match action {
                    Action::Routing(Route::Connect(k)) => self.connect_line(valley, area, k),
                    Action::Routing(Route::Disconnect(k)) => {
                        self.works.disconnect(area.feet, k.from, k.to, k.kind)
                    }
                    Action::Station(Station::Retrofit { id, target }) => {
                        self.check_payment(target.upgrade_cost()).and_then(|()| {
                            self.works.upgrade(valley, area, id, target)?;
                            self.paid(target.upgrade_cost(), 1);
                            crate::shift::vents::refresh(&mut self.works, buildings);
                            Ok(())
                        })
                    }
                    _ if view
                        .id()
                        .is_some_and(|id| self.works.reachable(area.feet, id)) =>
                    {
                        match action {
                            Action::Inventory(command) => {
                                self.pack.inventory_action(&mut self.works.factory, command)
                            }
                            Action::Research(Research::InsertOne(id, item)) => {
                                self.load_samples(id, Some(item))
                            }
                            Action::Research(Research::FillBoth(id)) => self.load_samples(id, None),
                            Action::Station(Station::Select {
                                id,
                                expected,
                                recipe,
                            }) => self
                                .pack
                                .select_recipe(&mut self.works.factory, id, expected, recipe)
                                .map(|message| receipt = message),
                            Action::Station(Station::Craft { recipe, batches }) => {
                                let kind = view
                                    .id()
                                    .and_then(|id| self.works.factory.stations.get(&id))
                                    .map(|s| s.kind);
                                if kind.is_some() && kind == recipe.bench() {
                                    self.craft_batches(recipe, batches).map(|_| ())
                                } else {
                                    Err("Open the matching crafting bench".into())
                                }
                            }
                            _ => solfall_console::apply(&mut self.works.factory, action),
                        }
                    }
                    _ => Err("Move closer to the station".into()),
                };
                if result.is_ok() {
                    self.works.sync(plant);
                }
                self.cue = Some(if result.is_ok() {
                    Cue::Resolve
                } else {
                    Cue::Reject
                });
                view.feedback(&self.works.factory, result);
                if !receipt.is_empty() {
                    view.inform(receipt);
                }
            }
        }
        self.revision += 1;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use solfall_sim::{
        Item::{GreenSample, RedSample},
        Tile,
    };

    #[test]
    fn research_tab_never_spends_locked_samples() {
        let mut field = Field::default();
        let f = &mut field.works.factory;
        let mut ids = Vec::new();
        for (x, kind) in [StationKind::Workbench, StationKind::ResearchBench]
            .into_iter()
            .enumerate()
        {
            for &(item, count) in kind.cost() {
                f.inventory.add(item, count);
            }
            ids.push(f.place(kind, Tile::new(x as i32, 0, 0)).unwrap());
        }
        let lab = ids[1];
        f.inventory.add(RedSample, 67);
        f.inventory.add(GreenSample, 2);
        let layout = &mut field.pack.layout;
        layout.reconcile(&f.inventory);
        let red = layout.find(RedSample).unwrap();
        let green = layout.find(GreenSample).unwrap();
        layout.toggle_lock(red);
        layout.toggle_lock(green);
        assert_eq!(layout.count(red), 64);
        assert!(field.load_samples(ids[0], None).is_err());
        assert!(
            field
                .load_samples(lab, Some(GreenSample))
                .unwrap_err()
                .contains("Unlock")
        );
        field.load_samples(lab, Some(RedSample)).unwrap();
        assert_eq!(field.works.factory.stations[&lab].input.get(RedSample), 1);
        field.load_samples(lab, None).unwrap();
        assert!(
            field
                .load_samples(lab, None)
                .unwrap_err()
                .contains("Unlock")
        );
        let f = &field.works.factory;
        assert_eq!(f.stations[&lab].input.get(RedSample), 3);
        assert_eq!(f.stations[&lab].input.get(GreenSample), 0);
        assert_eq!(f.inventory.get(RedSample), 64);
        assert_eq!(field.pack.layout.count(red), 64);
        assert_eq!(field.pack.layout.count(green), 2);
        field.pack.layout.toggle_lock(green);
        field.load_samples(lab, None).unwrap();
        assert_eq!(field.works.factory.stations[&lab].input.get(GreenSample), 2);
    }
}
