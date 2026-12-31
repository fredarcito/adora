//! Long collections: only the visible rows are drawn and only recent
//! thumbnails stay in memory, however many files the library has.
use super::*;
use std::collections::HashMap;

/// Thumbnails kept by each collection. More than any window shows at once.
const KEPT: usize = 140;

type Loaded = Result<std::sync::Arc<RenderImage>, ImageCacheError>;
struct Kept {
    /// Empty while the file is being read.
    image: std::rc::Rc<std::cell::RefCell<Option<Loaded>>>,
    /// Last drawing that used it.
    used: u64,
}
/// Each collection needs its own. The areas of the window redraw separately, so
/// a shared one could release a picture that another area still shows.
pub struct Thumbs {
    items: HashMap<Resource, Kept>,
    drawing: u64,
}
impl Thumbs {
    pub fn create<T: 'static>(cx: &mut Context<T>) -> Entity<Self> {
        cx.new(|_| Self {
            items: HashMap::new(),
            drawing: 0,
        })
    }
    /// A new drawing of the collection starts.
    pub fn begin(&mut self) {
        self.drawing += 1;
    }
    fn make_room(&mut self, w: &mut Window, cx: &mut App) {
        while self.items.len() >= KEPT {
            // What this drawing or the previous one shows is never released.
            let Some(oldest) = self
                .items
                .iter()
                .filter(|(_, v)| v.used + 1 < self.drawing)
                .min_by_key(|(_, v)| v.used)
                .map(|(k, _)| k.clone())
            else {
                return;
            };
            if let Some(old) = self.items.remove(&oldest)
                && let Some(Ok(image)) = old.image.take()
            {
                cx.drop_image(image, Some(w));
            }
        }
    }
}
impl ImageCache for Thumbs {
    fn load(&mut self, source: &Resource, w: &mut Window, cx: &mut App) -> Option<Loaded> {
        let drawing = self.drawing;
        if let Some(kept) = self.items.get_mut(source) {
            kept.used = drawing;
            return kept.image.borrow().clone();
        }
        self.make_room(w, cx);
        let reading = ImgResourceLoader::load(source.clone(), cx);
        let task = cx.background_executor().spawn(reading);
        let image = std::rc::Rc::<std::cell::RefCell<_>>::default();
        self.items.insert(
            source.clone(),
            Kept {
                image: image.clone(),
                used: drawing,
            },
        );
        let view = w.current_view();
        w.spawn(cx, async move |cx| {
            let loaded = task.await;
            image.replace(Some(loaded));
            cx.on_next_frame(move |_, cx| cx.notify(view));
        })
        .detach();
        None
    }
}
/// Goes back to the top when a collection starts to show something else.
#[derive(Default)]
pub struct Top(std::cell::Cell<u64>);
impl Top {
    pub fn follow(&self, shown: impl std::hash::Hash, scroll: &UniformListScrollHandle) {
        use std::hash::{DefaultHasher, Hasher};
        let mut hasher = DefaultHasher::new();
        shown.hash(&mut hasher);
        if self.0.replace(hasher.finish()) != hasher.finish() {
            let list = scroll.0.borrow().base_handle.clone();
            list.set_offset(Default::default());
        }
    }
}
/// How many tiles made by `fit` go in one row.
pub fn columns(width: f32, size: f32, gap: f32) -> usize {
    (((width + gap) / (size + gap)) as usize).max(1)
}
/// Rows of equal height that are only built while they are visible.
pub fn tiles(
    id: impl Into<ElementId>,
    count: usize,
    columns: usize,
    gap: f32,
    tile: impl Fn(&Workspace, usize, &mut Context<Workspace>) -> AnyElement + 'static,
    cx: &mut Context<Workspace>,
) -> UniformList {
    uniform_list(
        id,
        count.div_ceil(columns),
        cx.processor(move |this, rows: std::ops::Range<usize>, _, cx| {
            rows.map(|n| {
                let from = n * columns;
                div()
                    .w_full()
                    .flex()
                    .items_start()
                    .gap(px(gap))
                    .pb(px(gap))
                    .children((from..(from + columns).min(count)).map(|i| tile(this, i, cx)))
            })
            .collect::<Vec<_>>()
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::columns;
    #[test]
    fn a_row_holds_the_tiles_that_fit() {
        assert_eq!(columns(0., 80., 6.), 1);
        assert_eq!(columns(252., 80., 6.), 3);
        assert_eq!(columns(251., 80., 6.), 2);
    }
}
