use time::{UtcDateTime, Date, format_description::well_known::Rfc2822};

use std::collections::{HashMap, hash_map::Entry as HashEntry, BTreeMap, btree_map::Entry as BTreeEntry};
use std::rc::Rc;
use std::cell::RefCell;

const MAX_ROWS: usize = 5;
const MAX_SHELVES: usize = 5;
const MAX_LEVELS: usize = 5;
const MAX_ZONES: usize = 5;
const WAREHOUSE_SIZE: usize = MAX_ROWS * MAX_SHELVES * MAX_LEVELS * MAX_ZONES;

type ItemId = u32;

#[derive(Clone,Copy)]
pub struct WarehouseCoords{r: usize, s: usize, l: usize, z: usize}

impl WarehouseCoords {
    fn new() -> Self {
        Self { r: 0, s: 0, l: 0, z: 0 }
    }

    fn from(r: usize, s: usize, l: usize, z: usize) -> Self {
        Self { r, s, l, z }
    }

    pub fn from_flattened(index: usize) -> Self {
        let mut idx = index;
        let z  = idx % MAX_ZONES;
        idx /= MAX_ZONES;
        let l = idx % MAX_LEVELS;
        idx /= MAX_LEVELS;
        let s = idx % MAX_SHELVES;
        idx /= MAX_SHELVES;
        let r = idx;

        Self::from(r, s, l, z)
    }

    pub fn tuple_from_flattened(index: usize) -> (usize, usize, usize, usize) {
        let WarehouseCoords { r, s, l, z } = WarehouseCoords::from_flattened(index);
        (r, s, l, z)
    }

    fn to_flattened(&self) -> usize {
        let mut idx = 0;
        idx += self.r * MAX_SHELVES * MAX_LEVELS * MAX_ZONES;
        idx += self.s * MAX_LEVELS * MAX_ZONES;
        idx += self.l * MAX_ZONES;
        idx += self.z;

        idx
    }
}

struct WarehouseCoordsIter {
    coords: WarehouseCoords,
    left: usize,
    max_level: usize,
    level_extra_skip: usize,
    max_zone: usize,
    zone_extra_skip: usize,
}

impl WarehouseCoordsIter {
    fn new() -> Self {
        Self {
            coords: WarehouseCoords::new(),
            left: WAREHOUSE_SIZE,
            max_level: MAX_LEVELS,
            level_extra_skip: 0,
            max_zone: MAX_ZONES,
            zone_extra_skip: 0,
        }
    }

    fn from(coords: WarehouseCoords) -> Self {
        Self {
            coords,
            left: WAREHOUSE_SIZE,
            max_level: MAX_LEVELS,
            level_extra_skip: 0,
            max_zone: MAX_ZONES,
            zone_extra_skip: 0,
        }
    }

    fn from_flattened(index: usize) -> Self {
        let coords = WarehouseCoords::from_flattened(index);

        Self::from(coords)
    }

    fn for_oversized(&mut self, item_size: usize) {
        self.zone_extra_skip = item_size - 1;

        self.max_zone = MAX_ZONES - self.zone_extra_skip;
    }

    fn for_fragile(&mut self, max_level: usize) {
        self.level_extra_skip = (MAX_LEVELS - max_level) * MAX_ZONES;

        self.max_level = max_level;
    }
}

impl Iterator for WarehouseCoordsIter {
    type Item = WarehouseCoords;

    fn next(&mut self) -> Option<Self::Item> {
        if self.left == 0 { return None };

        let current = self.coords;

        self.left -= 1;

        self.coords.z += 1;
        if self.coords.z >= self.max_zone {
            self.left -= self.zone_extra_skip;
            self.coords.z = 0;
            self.coords.l += 1;
            if self.coords.l >= self.max_level {
                self.left -= self.level_extra_skip;
                self.coords.l = 0;
                self.coords.s += 1;
                if self.coords.s >= MAX_SHELVES {
                    self.coords.s = 0;
                    self.coords.r += 1;
                    if self.coords.r >= MAX_ROWS {
                        self.coords.r = 0;
                    }
                }
            }
        }

        Some(current)
    }
}

pub enum Quality {
    Normal,
    Oversized(u32),
    Fragile {
        max_level: u32,
        date: Date,
    },
}

pub struct Item {
    id: ItemId,
    name: String,
    quantity: u32,
    quality: Quality,
    timestamp: UtcDateTime,
    coords: Option<WarehouseCoords>,
}

impl Item {
    pub fn new(id: ItemId, name: String, quantity: u32, quality: Quality) -> Self {
        Self {
            id,
            name,
            quantity,
            quality,
            timestamp: UtcDateTime::now(),
            coords: None,
        }
    }

    pub fn set_coords(&mut self, coords: WarehouseCoords) {
        self.coords = Some(coords);
    }

    pub fn get_coords(&self) -> Option<WarehouseCoords> {
        self.coords
    }

    pub fn get_coords_tuple(&self) -> Option<(usize, usize, usize, usize)> {
        match self.coords {
            None => None,
            Some(c) => Some((c.r, c.s, c.l, c.z))
        }
    }

    fn get_item_size(&self) -> usize {
        match self.quality {
            Quality::Oversized(size) => size as usize,
            _ => 1,
        }
    }

    fn id_name(&self) -> (ItemId, String) {
        (self.id, self.name.clone())
    }

    pub fn fields_to_string(&self) -> (String, String, String, String, String, String) {
        let quality = match self.quality {
            Quality::Normal => String::from("Normal"),
            Quality::Oversized(..) => String::from("Oversized"),
            Quality::Fragile{..} => String::from("Fragile"),
        };
        (self.id.to_string(), self.name.clone(), self.quantity.to_string(), quality, self.get_item_size().to_string(), self.timestamp.format(&Rfc2822).unwrap())
    }

    pub fn get_expiration_date(&self) -> Option<Date> {
        match self.quality {
            Quality::Fragile{ max_level: _, date} => Some(date),
            _ => None,
        }
    }
}

type ItemRef = Rc<Item>;

type Zone = Option<ItemRef>;

type Level = Vec<Zone>;

type Shelf = Vec<Level>;

type Row = Vec<Shelf>;

pub enum AllocationStrategy{
    First,
    RR,
}

pub enum SearchType{
    ID,
    Name,
}

pub struct Warehouse {
    layout: Vec<Row>, // Row -> Vec<Shelf> -> Vec<Level> -> Vec<Zone> -> Option<Rc<RefCell<Item>>>
    by_id: HashMap<ItemId, Vec<ItemRef>>,
    by_name: HashMap<String, Vec<ItemRef>>,
    sorted_name: BTreeMap<String, Vec<ItemRef>>,
    rr: usize, // Last index for round robin allocation
}

impl Warehouse {
    pub fn new() -> Self {
        let rows = (0..MAX_ROWS).map(|_|
            (0..MAX_SHELVES).map(|_|
                (0..MAX_LEVELS).map(|_|
                    (0..MAX_ZONES).map(|_| None).collect())
                .collect())
            .collect())
        .collect(); // creates nested Vec of Rows -> Shelves -> Levels -> Empty Zones (None)

        Self {
            layout: rows,
            by_id: HashMap::new(),
            by_name: HashMap::new(),
            sorted_name: BTreeMap::new(),
            rr: 0,
        }
    }

    fn get(&self, coords: WarehouseCoords) -> &Zone {
        let WarehouseCoords { r, s, l, z } = coords;
        &self.layout[r][s][l][z]
    }

    fn get_mut(&mut self, coords: WarehouseCoords) -> &mut Zone {
        let WarehouseCoords { r, s, l, z } = coords;
        &mut self.layout[r][s][l][z]
    }

    fn check_empty(&self, coords: WarehouseCoords) -> bool {
        self.get(coords).is_none()
    }

    fn check_empty_with_size(&self, coords: WarehouseCoords, item_size: usize) -> bool {
        let difference = item_size - 1;

        if difference == 0 { return self.check_empty(coords); }

        let WarehouseCoords { r, s, l, z } = coords;
        let last_z = z + difference;

        if last_z >= MAX_ZONES { return false }

        for check in &self.layout[r][s][l][z..last_z] {
            if check.is_some() { return false }
        }

        true
    }

    pub fn find_valid_spot(&mut self, item: &Item, strategy: AllocationStrategy) -> Option<WarehouseCoords> {
        let start_index = match strategy {
            AllocationStrategy::First => 0,
            AllocationStrategy::RR => self.rr,
        };

        let mut coord_iter = WarehouseCoordsIter::from_flattened(start_index);
        let item_size = item.get_item_size();

        if item_size > MAX_ZONES { return None }

        match item.quality {
            Quality::Normal => {},
            Quality::Oversized(..) => { coord_iter.for_oversized(item_size); },
            Quality::Fragile { max_level, .. } => { coord_iter.for_fragile(max_level as usize); },
        }

        for coords in coord_iter {
            if self.check_empty_with_size(coords, item_size) { 
                if let AllocationStrategy::RR = strategy { self.rr = coords.to_flattened() + item_size }
                return Some(coords)
            };
        };

        None
    }

    pub fn add_item(&mut self, new_item: Item) -> Option<WarehouseCoords> {
        let coords = new_item.coords.unwrap();
        let item_size = new_item.get_item_size();
        if !self.check_empty_with_size(coords, item_size) { return None }


        let id = new_item.id;
        let name = new_item.name.clone().to_ascii_lowercase();

        let itemref = Rc::new(new_item);

        for coord in WarehouseCoordsIter::from(coords).take(item_size) {
            let WarehouseCoords {r, s, l, z} = coord;
            self.layout[r][s][l][z] = Some(itemref.clone());
        }

        self.sorted_name.entry(name.clone()).or_default().push(itemref.clone());

        self.by_id.entry(id).or_default().push(itemref.clone());
        self.by_name.entry(name).or_default().push(itemref); 

        return Some(coords)
    }

    pub fn search_item(&self, search_type: SearchType, query: String) -> Option<&Vec<ItemRef>> {
        match search_type {
            SearchType::ID => {
                let query = query.parse().unwrap();
                self.by_id.get(&query)
            },
            SearchType::Name => {
                self.by_name.get(&query.to_ascii_lowercase())
            },
        }
    }

    pub fn remove_item(&mut self, coords: WarehouseCoords) -> Option<Item> {
        let zone = self.get_mut(coords);

        match zone {
            None => return None,
            Some(item) => {
                let item = item.clone();
                let (id, name) = item.id_name();
                let item_size = item.get_item_size();
                let coords = item.get_coords().unwrap();

                if item_size == 1 {
                    *zone = None;
                }
                else {
                    for coord in WarehouseCoordsIter::from(coords).take(item_size) {
                        let zone = self.get_mut(coord);
                        *zone = None;
                    }
                }

                let name = name.to_ascii_lowercase();

                if let BTreeEntry::Occupied(entry) = self.sorted_name.entry(name.clone()).and_modify(|v| {
                    v.retain(| rc  | { !Rc::ptr_eq(rc,&item) });
                }) {
                    if entry.get().is_empty() {
                        entry.remove_entry();
                    }
                };

                if let HashEntry::Occupied(entry) = self.by_id.entry(id).and_modify(|v| {
                    v.retain(| rc  | { !Rc::ptr_eq(rc,&item) });
                }) {
                    if entry.get().is_empty() {
                        entry.remove_entry();
                    }
                };

                if let HashEntry::Occupied(entry) = self.by_name.entry(name).and_modify(|v| {
                    v.retain(| rc  | { !Rc::ptr_eq(rc,&item) });
                }) {
                    if entry.get().is_empty() {
                        entry.remove_entry();
                    }
                };

                match Rc::try_unwrap(item) {
                    Err(..) => { unreachable!(); }
                    Ok(item) => Some(item),
                }
            }
        }
    }

    pub fn get_sorted_list(&self) -> &BTreeMap<String, Vec<ItemRef>> {
       &self.sorted_name
    }
}
