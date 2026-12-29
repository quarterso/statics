//! Undo and redo for a calculation sheet: the sheet as it was before each change, and which calculation was open then.

use crate::samepart::Measures;
use crate::sheet::{Now, Sheet};

#[derive(Clone, Debug)]
struct Step {
    sheet: Sheet,
    at: Option<usize>,
}

#[derive(Clone, Debug, Default)]
pub struct Steps {
    back: Vec<Step>,
    on: Vec<Step>,
    /// The box that is being typed into. All that is typed into it in one go is one step.
    typing: Option<String>,
}

/// More than anybody goes back, and small: a sheet is a page of text.
const MOST: usize = 500;

impl Steps {
    /// Before a change that is a step of its own: a calculation added or removed, a choice, a material.
    pub fn before(&mut self, sheet: &Sheet, at: Option<usize>) {
        self.typing = None;
        self.keep(sheet, at);
    }

    /// Before a letter goes into the box with this key.
    pub fn typed(&mut self, sheet: &Sheet, at: Option<usize>, key: &str) {
        if self.typing.as_deref() != Some(key) {
            self.keep(sheet, at);
            self.typing = Some(key.into());
        }
    }

    fn keep(&mut self, sheet: &Sheet, at: Option<usize>) {
        self.on.clear();
        self.back.push(Step { sheet: sheet.clone(), at });
        if self.back.len() > MOST {
            self.back.remove(0);
        }
    }

    pub fn undo(&mut self, sheet: &mut Sheet, at: &mut Option<usize>) -> bool {
        Self::go(&mut self.back, &mut self.on, &mut self.typing, sheet, at)
    }

    pub fn redo(&mut self, sheet: &mut Sheet, at: &mut Option<usize>) -> bool {
        Self::go(&mut self.on, &mut self.back, &mut self.typing, sheet, at)
    }

    fn go(from: &mut Vec<Step>, to: &mut Vec<Step>, typing: &mut Option<String>, sheet: &mut Sheet, at: &mut Option<usize>) -> bool {
        *typing = None;
        let Some(s) = from.pop() else { return false };
        to.push(Step { sheet: std::mem::replace(sheet, s.sheet), at: *at });
        // What is shown is where the change was, so that it is seen.
        *at = s.at.filter(|n| *n < sheet.checks.len());
        true
    }

    /// A new sheet takes the part as it is, once it was read. The steps from before that are of the same part.
    pub fn part_read(&mut self, sha256: &str) {
        for s in self.back.iter_mut().chain(&mut self.on) {
            s.sheet.part_read(sha256);
        }
    }

    /// The sizes of that part go into those steps too, so that an undo does not lose them.
    pub fn sizes_read(&mut self, sizes: &Measures) {
        for s in self.back.iter_mut().chain(&mut self.on).map(|s| &mut s.sheet) {
            if s.measures.is_none() && s.part.as_ref().is_some_and(|p| p.sha256 == sizes.of) {
                s.measures = Some(sizes.clone());
            }
        }
    }
}

impl Now {
    /// The part that was read, held against the sheet as it is after an undo: "I checked the dimensions" may be taken back.
    pub fn again(self, sheet: &Sheet) -> Now {
        match (self, &sheet.part) {
            (Now::Same(s) | Now::Changed(s), Some(_)) => sheet.stand(s),
            (n, _) => n,
        }
    }
}
