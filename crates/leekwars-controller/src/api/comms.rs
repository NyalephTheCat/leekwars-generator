//! What AIs keep between them: heard `say`s, team message boxes, registers (AIs spec §8, §9).

use std::collections::BTreeMap;

/// Messages heard by each entity since its last AI execution ended (`listen`).
#[derive(Clone, Debug, Default)]
pub struct SayInbox {
    heard: Vec<Vec<(i32, String)>>,
}

impl SayInbox {
    /// Delivers a `say` from `author` to `receivers` (in order).
    pub fn deliver(&mut self, author: i32, text: &str, receivers: impl IntoIterator<Item = usize>) {
        for r in receivers {
            if self.heard.len() <= r {
                self.heard.resize_with(r + 1, Vec::new);
            }
            self.heard[r].push((author, text.to_owned()));
        }
    }

    /// What `entity` heard.
    pub fn heard(&self, entity: usize) -> &[(i32, String)] {
        self.heard.get(entity).map_or(&[], Vec::as_slice)
    }

    /// Empties `entity`'s list (end of its execution).
    pub fn clear(&mut self, entity: usize) {
        if let Some(h) = self.heard.get_mut(entity) {
            h.clear();
        }
    }
}

/// A team message: author fid, type, payload.
#[derive(Clone, Debug)]
pub struct Message<P> {
    /// Sender fid.
    pub author: i32,
    /// Message type.
    pub kind: i64,
    /// Payload (stored by reference by LeekScript hosts).
    pub payload: P,
}

/// Per-receiver message boxes, with the per-execution caps (200 from allies, 200 from
/// enemies).
#[derive(Clone, Debug)]
pub struct Mailbox<P> {
    boxes: Vec<(Vec<Message<P>>, u32, u32)>,
}

impl<P> Default for Mailbox<P> {
    fn default() -> Self {
        Mailbox { boxes: Vec::new() }
    }
}

/// Messages per receiver and per execution, from each side.
pub const MESSAGE_CAP: u32 = 200;

impl<P> Mailbox<P> {
    fn slot(&mut self, entity: usize) -> &mut (Vec<Message<P>>, u32, u32) {
        if self.boxes.len() <= entity {
            self.boxes.resize_with(entity + 1, || (Vec::new(), 0, 0));
        }
        &mut self.boxes[entity]
    }

    /// Whether `receiver`'s box still accepts a message from that side this execution.
    pub fn has_room(&self, receiver: usize, ally: bool) -> bool {
        self.boxes
            .get(receiver)
            .is_none_or(|b| (if ally { b.1 } else { b.2 }) < MESSAGE_CAP)
    }

    /// Offers a message to `receiver`'s box; `ally` = the sender is on its team. Returns
    /// whether it was accepted.
    pub fn offer(&mut self, receiver: usize, ally: bool, message: Message<P>) -> bool {
        let slot = self.slot(receiver);
        let count = if ally { &mut slot.1 } else { &mut slot.2 };
        if *count >= MESSAGE_CAP {
            return false;
        }
        *count += 1;
        slot.0.push(message);
        true
    }

    /// The box of an entity.
    pub fn messages(&self, entity: usize) -> &[Message<P>] {
        self.boxes.get(entity).map_or(&[], |b| b.0.as_slice())
    }

    /// Empties a box and resets its caps (end of the receiver's execution).
    pub fn clear(&mut self, entity: usize) {
        if let Some(b) = self.boxes.get_mut(entity) {
            b.0.clear();
            b.1 = 0;
            b.2 = 0;
        }
    }
}

/// Key length limit.
pub const REGISTER_KEY_MAX: usize = 100;
/// Value length limit.
pub const REGISTER_VALUE_MAX: usize = 5000;
/// Number of keys limit.
pub const REGISTER_COUNT_MAX: usize = 100;

/// One leek's registers, keys sorted by UTF-16 code units.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Registers {
    entries: BTreeMap<Vec<u16>, String>,
    /// Changed since loading (or created empty by a read): saved at the end.
    pub dirty: bool,
}

impl Registers {
    /// Registers loaded from the host.
    pub fn from_pairs(pairs: impl IntoIterator<Item = (String, String)>) -> Self {
        Registers {
            entries: pairs
                .into_iter()
                .map(|(k, v)| (k.encode_utf16().collect(), v))
                .collect(),
            dirty: false,
        }
    }

    /// A value.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries
            .get(&key.encode_utf16().collect::<Vec<u16>>())
            .map(String::as_str)
    }

    /// Sets a value; false beyond the limits.
    pub fn set(&mut self, key: &str, value: &str) -> bool {
        let k: Vec<u16> = key.encode_utf16().collect();
        if k.len() > REGISTER_KEY_MAX || value.encode_utf16().count() > REGISTER_VALUE_MAX {
            return false;
        }
        if !self.entries.contains_key(&k) && self.entries.len() >= REGISTER_COUNT_MAX {
            return false;
        }
        if self.entries.get(&k).map(String::as_str) != Some(value) {
            self.entries.insert(k, value.to_owned());
            self.dirty = true;
        }
        true
    }

    /// Removes a key.
    pub fn delete(&mut self, key: &str) {
        if self
            .entries
            .remove(&key.encode_utf16().collect::<Vec<u16>>())
            .is_some()
        {
            self.dirty = true;
        }
    }

    /// Every entry, sorted.
    pub fn entries(&self) -> impl Iterator<Item = (String, &str)> + '_ {
        self.entries
            .iter()
            .map(|(k, v)| (String::from_utf16_lossy(k), v.as_str()))
    }
}
