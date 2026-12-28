//! Operator actions cross the same reach and clearance checks as field shortcuts.
use super::{Area, Field, Plant, Player, Target, Valley, blocks_spawn, ground};
use bevy::prelude::*;
use solfall::console_view::{ConsoleView, Intent};
use solfall::sound::Cue;
use solfall_console::{Action, routing::Command as Route, station::Command as Station};

impl Field {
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
                            Action::Station(Station::Craft { recipe, batches }) => {
                                self.craft_batches(recipe, batches).map(|_| ())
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
            }
        }
        self.revision += 1;
        true
    }
}
