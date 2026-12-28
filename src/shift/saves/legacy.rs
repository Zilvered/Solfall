//! 0.0.2a used the same version-one envelope. Only the checkpoint worker
//! sees this conversion. Never rewrite a primary or a backup while loading.
use super::Snapshot;
use serde_json::{Error, Result, Value};
use solfall_sim::CRATE_CAPACITY;
use std::collections::BTreeSet;

impl Snapshot {
    pub(super) fn decode(bytes: &[u8]) -> Result<Self> {
        let mut snapshot = Self::decode_goods(bytes)?;
        // Wear records uses spent. When the lifetime doubles, double spent
        // uses too so each old tool keeps its remaining percentage.
        if !snapshot.extended_tool_life {
            snapshot.wear = snapshot.wear.saturating_mul(2);
            snapshot.pack.scale_wear(2);
            for drop in &mut snapshot.drops {
                drop.wear = drop.wear.saturating_mul(2);
            }
            snapshot.extended_tool_life = true;
        }
        if !snapshot.directed_belts {
            if snapshot
                .works
                .factory
                .links
                .iter()
                .any(|e| e.kind == solfall_sim::LinkKind::Belt)
            {
                snapshot.returned_belts = snapshot
                    .works
                    .factory
                    .retire_direct_belts(snapshot.drops.iter().map(|d| &d.stock))
                    .map_err(serde::de::Error::custom)?;
            }
            snapshot.directed_belts = true;
        }
        Ok(snapshot)
    }
    fn decode_goods(bytes: &[u8]) -> Result<Self> {
        // Current saves and old saves with only a hunger value take the direct
        // path. Serde ignores the old top-level food field, including zero.
        let error = match serde_json::from_slice(bytes) {
            Err(e) if e.is_data() => e,
            result => return result,
        };
        let mut copy: Value = serde_json::from_slice(bytes)?;
        if copy.get("food").is_none() || !retire_goods(&mut copy)? {
            return Err(error);
        }
        let mut snapshot: Self = serde_json::from_value(copy)?;
        snapshot.retired_goods = true;
        Ok(snapshot)
    }
}

fn invalid() -> Error {
    serde::de::Error::custom("Invalid legacy food inventory or belt")
}

fn number(value: &Value) -> Result<u64> {
    value.as_u64().ok_or_else(invalid)
}

fn retire_goods(copy: &mut Value) -> Result<bool> {
    let factory = copy
        .pointer_mut("/works/factory")
        .and_then(Value::as_object_mut)
        .ok_or_else(invalid)?;
    let mut changed = strip(
        factory.get_mut("inventory").ok_or_else(invalid)?,
        u32::MAX / 2,
    )?;
    let mut stores = BTreeSet::new();
    let stations = factory
        .get_mut("stations")
        .and_then(Value::as_object_mut)
        .ok_or_else(invalid)?;
    for station in stations.values_mut() {
        // No recipe accepted food. Only storage and junction outputs could hold it.
        let limit = match station["kind"].as_str() {
            Some("Crate") => CRATE_CAPACITY,
            Some("Merger" | "Splitter") => 1,
            _ => continue,
        };
        stores.insert(number(&station["id"])?);
        changed |= strip(&mut station["output"], limit)?;
    }
    let ticks = number(factory.get("ticks").ok_or_else(invalid)?)?;
    let links = factory
        .get_mut("links")
        .and_then(Value::as_array_mut)
        .ok_or_else(invalid)?;
    for link in links {
        changed |= trim_belt(link, ticks, &stores)?;
    }
    Ok(changed)
}

fn strip(stock: &mut Value, limit: u32) -> Result<bool> {
    let stock = stock.as_object_mut().ok_or_else(invalid)?;
    let mut changed = false;
    for key in ["Berries", "Roots"] {
        if let Some(stack) = stock.remove(key) {
            if !(1..=u64::from(limit)).contains(&number(&stack["count"])?)
                || !stack["marks"].as_array().is_some_and(Vec::is_empty)
                || (limit == 1 && !stock.is_empty())
            {
                return Err(invalid());
            }
            changed = true;
        }
    }
    Ok(changed)
}

/// A shortcut or a locked location can outlive the last item in the pack.
/// Keep unrelated references and positions even when there is no old stock.
pub(super) fn clear_retired_slots(layout: &mut Value) {
    for key in ["slots", "shortcuts"] {
        if let Some(items) = layout.get_mut(key).and_then(Value::as_array_mut) {
            for item in items {
                if food(item) {
                    *item = Value::Null;
                }
            }
        }
    }
}

fn food(item: &Value) -> bool {
    matches!(item.as_str(), Some("Berries" | "Roots"))
}

// The current validator still checks every retained item and route. Before
// discarding a food dispatch, check the original meter and timing as well.
fn trim_belt(link: &mut Value, ticks: u64, stores: &BTreeSet<u64>) -> Result<bool> {
    let cargo = link["cargo"].as_array().ok_or_else(invalid)?;
    if !food(&link["last_item"]) && !cargo.iter().any(|c| food(&c["item"])) {
        return Ok(false);
    }
    // The old belt sent one item per 40 ticks and travelled 10 ticks/section.
    const SPACING: u64 = 40;
    let travel = number(&link["sections"])?
        .checked_mul(10)
        .ok_or_else(invalid)?;
    let transfers = number(&link["transfers"])?;
    let last = number(&link["last_tick"])?;
    if link["kind"] != "Belt"
        || !stores.contains(&number(&link["from"])?)
        || !stores.contains(&number(&link["to"])?)
        || last > ticks
        || !last.is_multiple_of(SPACING)
        || !(1..=last / SPACING).contains(&transfers)
        || cargo.len() as u64 > transfers.min(travel.div_ceil(SPACING))
        || cargo
            .last()
            .is_some_and(|c| c["item"] != link["last_item"] || c["dispatched"] != last)
    {
        return Err(invalid());
    }
    let mut previous = 0;
    for item in cargo {
        let sent = number(&item["dispatched"])?;
        if sent <= previous
            || !sent.is_multiple_of(SPACING)
            || sent.checked_add(travel) != Some(number(&item["arrival"])?)
            || (food(&item["item"]) && !item["proof"].is_null())
        {
            return Err(invalid());
        }
        previous = sent;
    }

    let count = cargo.len() as u64;
    let cargo = link["cargo"].as_array_mut().ok_or_else(invalid)?;
    cargo.retain(|c| !food(&c["item"]));
    // Preserve the timestamps, proof and order of every surviving dispatch.
    // If only a retired item identifies the last transfer, reset that meter.
    let (total, item, tick) = match cargo.last() {
        Some(c) => (
            transfers - (count - cargo.len() as u64),
            c["item"].clone(),
            c["dispatched"].clone(),
        ),
        None => (0, Value::Null, Value::from(0)),
    };
    link["transfers"] = Value::from(total);
    link["last_item"] = item;
    link["last_tick"] = tick;
    Ok(true)
}
