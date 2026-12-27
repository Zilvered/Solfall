//! An explicit, bounded alternative to bulk feeding for the first steam line.
//! Nothing is ordered or reserved until the player confirms a batch.
use super::*;
use crate::shift::guide::batch_target;
use solfall_sim::{BUFFER, FUELS, Station};

struct Batch {
    loads: Vec<(Item, u32)>,
    mixes: u32,
    hint: String,
}

impl Field {
    pub(in crate::shift) fn batch_hint(&self, s: &Station) -> Option<String> {
        self.batch(s).ok().map(|batch| batch.hint)
    }

    pub(in crate::shift) fn batch_button(&self, s: &Station) -> Option<String> {
        if !matches!(s.kind, Kind::Hearth | Kind::Crusher) {
            return None;
        }
        let batch = self.batch(s).ok()?;
        let [(first, n), rest @ ..] = batch.loads.as_slice() else {
            return None;
        };
        // Up to three fuel types can be mixed. Show their combined count
        // on the narrow button, including fuel-only top-ups.
        let fuel = rest.iter().map(|(_, n)| n).sum::<u32>();
        Some(if fuel == 0 {
            format!("Load {n} {}", first.name())
        } else if FUELS.contains(first) {
            format!("Load {} fuel", fuel + n)
        } else {
            format!("Load {n} {} + {fuel} fuel", first.name())
        })
    }

    fn batch(&self, s: &Station) -> Result<Batch, String> {
        let f = &self.works.factory;
        let recipe = if s.kind == Kind::Workbench {
            Some(self.workshop.bench_job())
        } else {
            s.recipe
        };
        let (r, target) = recipe
            .and_then(|r| batch_target(f, s, r).map(|n| (r, n)))
            .ok_or("No workshop batch for this recipe")?;
        // A stopped machine needs attention even when the line already has
        // enough material. Never suggest bulk loading to resolve a fault.
        if s.kind != Kind::Workbench && s.paused {
            return Err("P · Resume before loading a workshop batch".into());
        }
        if s.blocked_vent {
            return Err(f.status(s.id));
        }
        if target == 0
            && r == Recipe::CrushedCopper
            && let Some(other) = f.stations.values().find(|m| {
                m.id != s.id && m.kind == Kind::Crusher && m.input.get(Item::RawCopper) > 0
            })
        {
            return Err(format!("Copper already loaded in crusher #{}", other.id));
        }
        if target == 0 {
            return Err("Workshop supplied · Use C for more".into());
        }
        let stock = |i| self.pack.unlocked_count(i).min(f.inventory.get(i));
        if r == Recipe::BronzeBlend {
            let mut mixes = target;
            for &(item, n) in r.inputs() {
                mixes = mixes.min(stock(item) / n);
                if mixes == 0 {
                    return Err(format!(
                        "Need {} more unlocked {}",
                        n - stock(item),
                        item.name()
                    ));
                }
            }
            f.can_craft(r, mixes)?;
            return Ok(Batch {
                loads: r.inputs().iter().map(|&(i, n)| (i, n * mixes)).collect(),
                mixes,
                hint: format!("G   Mix {} for steam", mixes * r.output().1),
            });
        }
        // All supported machine recipes take one non-fuel ingredient per run.
        let item = r.inputs()[0].0;
        let queued = s.input.get(item);
        let (product, size) = r.output();
        let room = BUFFER.saturating_sub(s.output.get(product)) / size;
        if room == 0 {
            return Err("The output tray is full".into());
        }
        let mut runs = target
            .min(room)
            .min(queued + stock(item).min(s.space(item)));
        if runs == 0 {
            return Err(format!("Need unlocked {}", item.name()));
        }
        let mut loads = Vec::new();
        if s.kind == Kind::Hearth {
            // Credit includes the in-flight smelt until the ingot lands.
            let mut heat = s.smelts_left()
                + FUELS
                    .iter()
                    .map(|&i| s.input.get(i) * i.smelts())
                    .sum::<u32>();
            for fuel in FUELS {
                let n = runs
                    .saturating_sub(heat)
                    .div_ceil(fuel.smelts())
                    .min(stock(fuel))
                    .min(s.space(fuel));
                if n > 0 {
                    loads.push((fuel, n));
                    heat += n * fuel.smelts();
                }
            }
            runs = runs.min(heat);
            if runs == 0 {
                return Err("Need unlocked coal, charcoal or wood for fuel".into());
            }
        }
        let add = runs.saturating_sub(queued);
        if add > 0 {
            loads.insert(0, (item, add));
        }
        if loads.is_empty() {
            return Err("Workshop batch already loaded".into());
        }
        let mut hint = format!("G   Load {}", bill(&loads));
        if r == Recipe::Copper {
            let left = f.inventory.get(item) - add;
            hint.push_str(&format!("   /   {left} ore left in pack"));
        }
        Ok(Batch {
            loads,
            mixes: 0,
            hint,
        })
    }

    pub(super) fn load_batch(&mut self, id: Id) -> Result<String, String> {
        let order = self.batch(&self.works.factory.stations[&id])?;
        let outcome = if order.mixes > 0 {
            self.works.factory.craft(Recipe::BronzeBlend, order.mixes)?;
            self.pack.remember(Recipe::BronzeBlend);
            format!(
                "Made {} Bronze blend",
                order.mixes * Recipe::BronzeBlend.output().1
            )
        } else {
            for &(item, n) in &order.loads {
                self.works.factory.insert(id, item, n)?;
            }
            format!("Loaded {}", bill(&order.loads))
        };
        for (item, n) in order.loads {
            self.pack.spent_unlocked(item, n);
        }
        Ok(outcome)
    }
}
