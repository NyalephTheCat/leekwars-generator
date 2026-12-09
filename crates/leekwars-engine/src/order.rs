//! The play order: a list of entities, a cursor and a turn counter.

use crate::map::EntityId;

/// The play order.
#[derive(Debug, PartialEq, Eq)]
pub struct Order {
    entities: Vec<EntityId>,
    position: isize,
    turn: i32,
}

impl Clone for Order {
    fn clone(&self) -> Self {
        Order {
            entities: self.entities.clone(),
            position: self.position,
            turn: self.turn,
        }
    }

    fn clone_from(&mut self, source: &Self) {
        self.entities.clone_from(&source.entities);
        self.position = source.position;
        self.turn = source.turn;
    }
}

impl Order {
    /// An order playing `entities` in this sequence, from turn 1.
    pub fn new(entities: Vec<EntityId>) -> Self {
        Order {
            entities,
            position: 0,
            turn: 1,
        }
    }

    /// Current turn number.
    pub fn turn(&self) -> i32 {
        self.turn
    }

    /// The entity whose turn it is.
    pub fn current(&self) -> Option<EntityId> {
        usize::try_from(self.position)
            .ok()
            .and_then(|p| self.entities.get(p))
            .copied()
    }

    /// Moves to the next entity; returns `true` when this starts a new round (turn + 1).
    pub fn advance(&mut self) -> bool {
        self.position += 1;
        let len = self.entities.len() as isize;
        if len > 0 && self.position >= len {
            self.turn += 1;
            self.position %= len;
            return true;
        }
        false
    }

    /// Entities in play order.
    pub fn entities(&self) -> &[EntityId] {
        &self.entities
    }

    /// Whether an entity is in the order.
    pub fn contains(&self, entity: EntityId) -> bool {
        self.entities.contains(&entity)
    }

    /// Inserts `entity` right after `owner`; does nothing if `owner` is not in the order. The
    /// cursor is not adjusted.
    pub fn insert_after(&mut self, owner: EntityId, entity: EntityId) {
        if let Some(i) = self.entities.iter().position(|&e| e == owner) {
            self.entities.insert(i + 1, entity);
        }
    }

    /// Inserts at an index; inserting at or before the cursor moves the cursor along.
    pub fn insert_at(&mut self, index: usize, entity: EntityId) {
        let index = index.min(self.entities.len());
        self.entities.insert(index, entity);
        if index as isize <= self.position {
            self.position += 1;
        }
    }

    /// Index of an entity.
    pub fn index_of(&self, entity: EntityId) -> Option<usize> {
        self.entities.iter().position(|&e| e == entity)
    }

    /// Removes an entity; removing at or before the cursor moves the cursor back.
    pub fn remove(&mut self, entity: EntityId) {
        if let Some(i) = self.index_of(entity) {
            if i as isize <= self.position {
                self.position -= 1;
            }
            self.entities.remove(i);
        }
    }
}
