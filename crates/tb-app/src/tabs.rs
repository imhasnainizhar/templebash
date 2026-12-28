//! The tabs of one window, in bar order. Stands in for `tb_panes::Workspace`, which is still a
//! stub; a tab holds one item until splits arrive.

/// Never empty while the window is open.
pub struct Tabs<T> {
    items: Vec<T>,
    active: usize,
}

impl<T> Tabs<T> {
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            active: 0,
        }
    }

    /// Adds a tab at the end and makes it active.
    pub fn push(&mut self, item: T) {
        self.items.push(item);
        self.active = self.items.len() - 1;
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn iter(&self) -> std::slice::Iter<'_, T> {
        self.items.iter()
    }

    pub fn iter_mut(&mut self) -> std::slice::IterMut<'_, T> {
        self.items.iter_mut()
    }

    pub fn active_index(&self) -> usize {
        self.active
    }

    pub fn active(&self) -> Option<&T> {
        self.items.get(self.active)
    }

    pub fn active_mut(&mut self) -> Option<&mut T> {
        self.items.get_mut(self.active)
    }

    /// False when there is no tab at `index`.
    pub fn select(&mut self, index: usize) -> bool {
        let there = index < self.items.len();
        if there {
            self.active = index;
        }
        there
    }

    /// The next tab for `1`, the one before for `-1`, wrapping around.
    pub fn step(&mut self, by: isize) {
        let len = self.items.len().cast_signed();
        if len > 0 {
            self.active = (self.active.cast_signed() + by)
                .rem_euclid(len)
                .cast_unsigned();
        }
    }

    /// Takes a tab out. When it was the active one, its left neighbour becomes active.
    pub fn remove(&mut self, index: usize) -> Option<T> {
        if index >= self.items.len() {
            return None;
        }
        if index <= self.active {
            self.active = self.active.saturating_sub(1);
        }
        Some(self.items.remove(index))
    }
}
