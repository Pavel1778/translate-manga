use crate::stitcher::PageInfo;
use crate::util;
use image::RgbImage;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;

pub enum HistoryEntry {
    Patch {
        x: u32,
        y: u32,
        before: RgbImage,
        after: RgbImage,
    },
    Replace {
        before: RgbImage,
        after: RgbImage,
    },
    Crop {
        before: RgbImage,
        after: RgbImage,
        before_pages: Vec<PageInfo>,
        after_pages: Vec<PageInfo>,
    },
}

pub struct Document {
    pub original: RgbImage,
    pub clean: RgbImage,
    pub history: Vec<HistoryEntry>,
    pub index: usize,
    pub title: String,
    pub path: Option<PathBuf>,
    pub pages: usize,
    pub page_infos: Vec<PageInfo>,
}

impl Document {
    pub fn new(
        original: RgbImage,
        title: String,
        path: Option<PathBuf>,
        pages: usize,
        page_infos: Vec<PageInfo>,
    ) -> Self {
        let clean = original.clone();
        Self {
            original,
            clean,
            history: Vec::new(),
            index: 0,
            title,
            path,
            pages,
            page_infos,
        }
    }

    pub fn width(&self) -> u32 {
        self.clean.width()
    }

    pub fn height(&self) -> u32 {
        self.clean.height()
    }

    pub fn rev(&self) -> u64 {
        self.index as u64
    }

    pub fn push(&mut self, entry: HistoryEntry) {
        self.history.truncate(self.index);
        self.history.push(entry);
        self.index += 1;
        while self.history.len() > 60 {
            self.history.remove(0);
            self.index = self.index.saturating_sub(1);
        }
    }

    pub fn undo(&mut self) -> bool {
        if self.index == 0 {
            return false;
        }
        self.index -= 1;
        let index = self.index;
        let Document { history, clean, .. } = self;
        match &history[index] {
            HistoryEntry::Patch { x, y, before, .. } => {
                util::blit(clean, before, *x as i32, *y as i32)
            }
            HistoryEntry::Replace { before, .. } => {
                *clean = before.clone();
            }
            HistoryEntry::Crop {
                before,
                before_pages,
                ..
            } => {
                *clean = before.clone();
                self.page_infos = before_pages.clone();
            }
        }
        true
    }

    pub fn redo(&mut self) -> bool {
        if self.index >= self.history.len() {
            return false;
        }
        let index = self.index;
        let Document { history, clean, .. } = self;
        match &history[index] {
            HistoryEntry::Patch { x, y, after, .. } => {
                util::blit(clean, after, *x as i32, *y as i32)
            }
            HistoryEntry::Replace { after, .. } => {
                *clean = after.clone();
            }
            HistoryEntry::Crop {
                after, after_pages, ..
            } => {
                *clean = after.clone();
                self.page_infos = after_pages.clone();
            }
        }
        self.index += 1;
        true
    }

    pub fn apply_patch(&mut self, patch: crate::cleaner::Patch) {
        util::blit(
            &mut self.clean,
            &patch.after,
            patch.x as i32,
            patch.y as i32,
        );
        self.push(HistoryEntry::Patch {
            x: patch.x,
            y: patch.y,
            before: patch.before,
            after: patch.after,
        });
    }

    pub fn apply_crop(&mut self, new_image: RgbImage, new_pages: Vec<PageInfo>) {
        let before = self.clean.clone();
        let before_pages = self.page_infos.clone();
        self.clean = new_image;
        self.page_infos = new_pages;
        self.push(HistoryEntry::Crop {
            before,
            after: self.clean.clone(),
            before_pages,
            after_pages: self.page_infos.clone(),
        });
    }

    pub fn apply_replace(&mut self, new_image: RgbImage) {
        let before = self.clean.clone();
        self.clean = new_image;
        self.push(HistoryEntry::Replace {
            before,
            after: self.clean.clone(),
        });
    }
}

pub struct AppState {
    pub doc: Mutex<Option<Document>>,
    pub startup_path: Mutex<Option<String>>,
    pub current_project: Mutex<Option<String>>,
    pub ocr_cancel: AtomicBool,
    pub dirty: AtomicBool,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            doc: Mutex::new(None),
            startup_path: Mutex::new(std::env::args().nth(1)),
            current_project: Mutex::new(None),
            ocr_cancel: AtomicBool::new(false),
            dirty: AtomicBool::new(false),
        }
    }
}
