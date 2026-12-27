//! File explorer: a folder tree, a file list with list and grid views, search,
//! rename, delete and a context menu.
//!
//! Copy this file into your project, then:
//!
//! 1. Call [`init`] once, after `gpui_kit::init(cx)`, to bind the shortcuts.
//! 2. Open a window with `TitleBar::window_options()` and [`FileExplorer::new`],
//!    passing your own files or [`sample_files`].
//! 3. Subscribe to [`ExplorerEvent`] to do the real work: open, rename and
//!    delete files on disk, in the cloud, or wherever your files live.
//!
//! The block does no I/O. It updates its own copy of the files so the UI
//! responds at once, and reports every change as an event.

use std::collections::HashSet;

use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Selectable as _, Sizable as _,
    StyledExt as _, TitleBar, WindowExt as _,
    breadcrumb::{Breadcrumb, BreadcrumbItem},
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{Input, InputEvent, InputState},
    list::ListItem,
    menu::{ContextMenuExt as _, PopupMenu, PopupMenuItem},
    notification::Notification,
    tree::{TreeEvent, TreeItem, TreeState, tree},
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, ClipboardItem, Context, Entity, EventEmitter, FocusHandle,
    Focusable, InteractiveElement as _, IntoElement, KeyBinding, KeyDownEvent, MouseButton,
    MouseDownEvent, ParentElement as _, Render, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, actions, div, px,
};

const KEY_CONTEXT: &str = "FileExplorer";
const LIST_CONTEXT: &str = "FileList";
const EDIT_CONTEXT: &str = "FileExplorerEdit";

/// Width of one tile in grid view, including its gap.
const TILE_WIDTH: f32 = 108.;
const SIDEBAR_WIDTH: f32 = 200.;

actions!(
    file_explorer,
    [
        GoBack,
        GoForward,
        GoUp,
        NewFolder,
        FocusSearch,
        ListView,
        GridView,
        CopyPath,
        EditAddress,
        SelectPrevious,
        SelectNext,
        SelectLeft,
        SelectRight,
        ExtendPrevious,
        ExtendNext,
        SelectFirst,
        SelectLast,
        SelectAll,
        Open,
        Rename,
        Delete,
        CancelEdit,
    ]
);

/// Cmd on macOS, Ctrl elsewhere.
macro_rules! shortcut {
    ($key:literal) => {
        if cfg!(target_os = "macos") {
            concat!("cmd-", $key)
        } else {
            concat!("ctrl-", $key)
        }
    };
}

/// Bind the block's keyboard shortcuts.
pub fn init(cx: &mut App) {
    let mac = cfg!(target_os = "macos");
    let window = Some(KEY_CONTEXT);
    let list = Some(LIST_CONTEXT);
    cx.bind_keys([
        KeyBinding::new(if mac { "cmd-[" } else { "alt-left" }, GoBack, window),
        KeyBinding::new(if mac { "cmd-]" } else { "alt-right" }, GoForward, window),
        KeyBinding::new(if mac { "cmd-up" } else { "alt-up" }, GoUp, window),
        KeyBinding::new(shortcut!("shift-n"), NewFolder, window),
        KeyBinding::new(shortcut!("f"), FocusSearch, window),
        KeyBinding::new(shortcut!("1"), ListView, window),
        KeyBinding::new(shortcut!("2"), GridView, window),
        KeyBinding::new(shortcut!("shift-c"), CopyPath, window),
        KeyBinding::new(shortcut!("l"), EditAddress, window),
        KeyBinding::new(if mac { "cmd-l" } else { "alt-d" }, EditAddress, window),
        // Only while the file list has focus, so typing in an input is unaffected.
        KeyBinding::new("up", SelectPrevious, list),
        KeyBinding::new("down", SelectNext, list),
        KeyBinding::new("left", SelectLeft, list),
        KeyBinding::new("right", SelectRight, list),
        KeyBinding::new("shift-up", ExtendPrevious, list),
        KeyBinding::new("shift-down", ExtendNext, list),
        KeyBinding::new("home", SelectFirst, list),
        KeyBinding::new("end", SelectLast, list),
        KeyBinding::new(shortcut!("a"), SelectAll, list),
        KeyBinding::new("enter", Open, list),
        KeyBinding::new("backspace", GoUp, list),
        KeyBinding::new("f2", Rename, list),
        KeyBinding::new(if mac { "cmd-backspace" } else { "delete" }, Delete, list),
        // Escape in the search, address or rename input, once the input has nothing to clear.
        KeyBinding::new("escape", CancelEdit, Some(EDIT_CONTEXT)),
    ]);
}

// ---------------------------------------------------------------------------
// Data: replace with your own files.
// ---------------------------------------------------------------------------

/// A file or folder. A folder has `children`; a file has a `size` in bytes.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub name: SharedString,
    pub modified: SharedString,
    pub size: u64,
    pub children: Option<Vec<Entry>>,
}

impl Entry {
    pub fn folder(name: &str, modified: &str, children: Vec<Entry>) -> Self {
        Self {
            name: name.to_string().into(),
            modified: modified.to_string().into(),
            size: 0,
            children: Some(children),
        }
    }

    pub fn file(name: &str, modified: &str, size: u64) -> Self {
        Self {
            name: name.to_string().into(),
            modified: modified.to_string().into(),
            size,
            children: None,
        }
    }

    pub fn is_folder(&self) -> bool {
        self.children.is_some()
    }

    fn kind(&self) -> &'static str {
        if self.is_folder() {
            return "Folder";
        }
        match self.name.rsplit_once('.').map(|(_, ext)| ext) {
            Some("txt") => "Text",
            Some("md") => "Markdown",
            Some("csv") => "CSV",
            Some("pdf") => "PDF",
            Some("zip") => "Archive",
            Some("jpg" | "png") => "Image",
            Some("html") => "HTML",
            Some("css") => "CSS",
            Some("toml") => "TOML",
            Some("rs") => "Rust",
            _ => "File",
        }
    }

    fn size_label(&self) -> String {
        match &self.children {
            Some(children) if children.len() == 1 => "1 item".into(),
            Some(children) => format!("{} items", children.len()),
            None if self.size < 1_000 => format!("{} B", self.size),
            None if self.size < 1_000_000 => format!("{:.1} KB", self.size as f64 / 1e3),
            None => format!("{:.1} MB", self.size as f64 / 1e6),
        }
    }
}

/// Sample files. The first entry is the root folder.
pub fn sample_files() -> Entry {
    use Entry as E;
    E::folder(
        "Home",
        "2026-12-24 12:00",
        vec![
            E::folder(
                "Desktop",
                "2026-12-20 09:12",
                vec![E::file("todo.txt", "2026-12-20 09:12", 1_200)],
            ),
            E::folder(
                "Documents",
                "2026-12-23 15:27",
                vec![
                    E::folder(
                        "Projects",
                        "2026-12-23 15:27",
                        vec![
                            E::folder(
                                "Website",
                                "2026-12-18 17:41",
                                vec![
                                    E::file("index.html", "2026-12-18 17:40", 4_200),
                                    E::file("styles.css", "2026-12-18 17:41", 2_900),
                                ],
                            ),
                            E::folder(
                                "Desktop app",
                                "2026-12-23 15:27",
                                vec![
                                    E::file("Cargo.toml", "2026-12-22 11:03", 600),
                                    E::file("main.rs", "2026-12-23 15:27", 8_400),
                                ],
                            ),
                        ],
                    ),
                    E::file("Budget.csv", "2026-12-01 08:30", 18_400),
                    E::file("Meeting notes.md", "2026-12-19 14:02", 6_100),
                    E::file("Resume.pdf", "2026-11-14 10:45", 214_000),
                ],
            ),
            E::folder(
                "Downloads",
                "2026-12-24 12:00",
                vec![
                    E::file("archive.zip", "2026-12-21 21:15", 48_200_000),
                    E::file("photo.jpg", "2026-12-24 12:00", 3_400_000),
                ],
            ),
            E::folder("Music", "2026-10-02 18:00", vec![]),
            E::folder(
                "Pictures",
                "2026-08-11 09:05",
                vec![
                    E::folder(
                        "Holiday",
                        "2026-08-11 09:05",
                        vec![
                            E::file("beach.jpg", "2026-08-10 16:20", 4_100_000),
                            E::file("hills.jpg", "2026-08-11 09:05", 3_800_000),
                        ],
                    ),
                    E::file("avatar.png", "2026-05-30 13:10", 92_000),
                ],
            ),
        ],
    )
}

/// What the user did. Paths are `/`-separated and start at the root folder,
/// such as `Home/Documents/Budget.csv`.
#[derive(Clone, Debug, PartialEq)]
pub enum ExplorerEvent {
    Navigate(String),
    OpenFile(String),
    Rename { from: String, to: String },
    Delete(Vec<String>),
    CreateFolder(String),
    CopyPath(Vec<String>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewMode {
    List,
    Grid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortKey {
    Name,
    Modified,
    Size,
    Kind,
}

// ---------------------------------------------------------------------------
// View
// ---------------------------------------------------------------------------

pub struct FileExplorer {
    root: Entry,
    /// The open folder, as names from the root: `["Home", "Documents"]`.
    path: Vec<SharedString>,
    back: Vec<Vec<SharedString>>,
    forward: Vec<Vec<SharedString>>,
    selected: Vec<SharedString>,
    /// The entry the keyboard moves from.
    lead: Option<SharedString>,
    view: ViewMode,
    sort: SortKey,
    ascending: bool,
    expanded: HashSet<SharedString>,
    tree: Entity<TreeState>,
    search: Entity<InputState>,
    /// The address bar's text box, while it replaces the breadcrumb.
    address: Option<Entity<InputState>>,
    renaming: Option<(SharedString, Entity<InputState>)>,
    focus_handle: FocusHandle,
    list_focus: FocusHandle,
    list_scroll: ScrollHandle,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<ExplorerEvent> for FileExplorer {}

impl Focusable for FileExplorer {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl FileExplorer {
    /// Opens `root` with `start` as the open folder, such as `["Home", "Documents"]`.
    pub fn new(root: Entry, start: &[&str], window: &mut Window, cx: &mut Context<Self>) -> Self {
        let tree = cx.new(|cx| TreeState::new(cx));
        let search = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Search this folder")
                .clean_on_escape()
        });
        let _subscriptions = vec![
            cx.subscribe(&tree, |this, _, event: &TreeEvent, _| match event {
                TreeEvent::Expanded(id) => {
                    this.expanded.insert(id.clone());
                }
                TreeEvent::Collapsed(id) => {
                    this.expanded.remove(id);
                }
            }),
            // Picking a folder in the tree, by mouse or arrow keys, opens it.
            cx.observe_in(&tree, window, |this, tree, window, cx| {
                let Some(id) = tree.read(cx).selected_item().map(|item| item.id.clone()) else {
                    return;
                };
                if id != path_id(&this.path) {
                    let path = id.split('/').map(|s| s.to_string().into()).collect();
                    this.go(path, window, cx);
                }
            }),
            cx.subscribe_in(
                &search,
                window,
                |this, _, event: &InputEvent, window, cx| match event {
                    InputEvent::Change => this.select_first(cx),
                    InputEvent::PressEnter { .. } => window.focus(&this.list_focus, cx),
                    _ => {}
                },
            ),
        ];

        let list_focus = cx.focus_handle().tab_stop(true);
        window.focus(&list_focus, cx);
        let mut this = Self {
            root,
            path: start.iter().map(|s| s.to_string().into()).collect(),
            back: Vec::new(),
            forward: Vec::new(),
            selected: Vec::new(),
            lead: None,
            view: ViewMode::List,
            sort: SortKey::Name,
            ascending: true,
            expanded: HashSet::new(),
            tree,
            search,
            address: None,
            renaming: None,
            focus_handle: cx.focus_handle(),
            list_focus,
            list_scroll: ScrollHandle::new(),
            _subscriptions,
        };
        if this.folder().is_none() {
            this.path = vec![this.root.name.clone()];
        }
        this.opened(window, cx);
        this
    }

    pub fn path(&self) -> String {
        path_id(&self.path).to_string()
    }

    pub fn selected(&self) -> &[SharedString] {
        &self.selected
    }

    pub fn view_mode(&self) -> ViewMode {
        self.view
    }

    pub fn is_editing_address(&self) -> bool {
        self.address.is_some()
    }

    pub fn is_renaming(&self) -> bool {
        self.renaming.is_some()
    }

    /// The names in the open folder, in display order (search and sort applied).
    pub fn visible_names(&self, cx: &App) -> Vec<SharedString> {
        self.entries(cx).iter().map(|e| e.name.clone()).collect()
    }

    // -- Data ---------------------------------------------------------------

    fn folder(&self) -> Option<&Entry> {
        self.path[1..].iter().try_fold(&self.root, |entry, name| {
            entry.children.as_ref()?.iter().find(|c| &c.name == name)
        })
    }

    fn folder_mut(&mut self) -> Option<&mut Vec<Entry>> {
        let mut entry = &mut self.root;
        for name in &self.path[1..] {
            entry = entry
                .children
                .as_mut()?
                .iter_mut()
                .find(|c| &c.name == name)?;
        }
        entry.children.as_mut()
    }

    fn entries(&self, cx: &App) -> Vec<&Entry> {
        let query = self.search.read(cx).value().to_lowercase();
        let Some(children) = self.folder().and_then(|f| f.children.as_ref()) else {
            return Vec::new();
        };
        let mut entries: Vec<&Entry> = children
            .iter()
            .filter(|e| e.name.to_lowercase().contains(&query))
            .collect();
        entries.sort_by(|a, b| {
            let order = match self.sort {
                SortKey::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                SortKey::Modified => a.modified.cmp(&b.modified),
                SortKey::Size => a.size.cmp(&b.size),
                SortKey::Kind => a.kind().cmp(b.kind()),
            };
            // Folders always come first.
            b.is_folder().cmp(&a.is_folder()).then(if self.ascending {
                order
            } else {
                order.reverse()
            })
        });
        entries
    }

    fn full_path(&self, name: &str) -> String {
        format!("{}/{name}", path_id(&self.path))
    }

    fn selected_paths(&self) -> Vec<String> {
        self.selected.iter().map(|n| self.full_path(n)).collect()
    }

    // -- Navigation ---------------------------------------------------------

    fn go(&mut self, path: Vec<SharedString>, window: &mut Window, cx: &mut Context<Self>) {
        if path == self.path {
            return;
        }
        self.back.push(std::mem::replace(&mut self.path, path));
        self.forward.clear();
        self.opened(window, cx);
    }

    fn go_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(path) = self.back.pop() {
            self.forward.push(std::mem::replace(&mut self.path, path));
            self.opened(window, cx);
        }
    }

    fn go_forward(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(path) = self.forward.pop() {
            self.back.push(std::mem::replace(&mut self.path, path));
            self.opened(window, cx);
        }
    }

    fn go_up(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.path.len() > 1 {
            let parent = self.path[..self.path.len() - 1].to_vec();
            self.go(parent, window, cx);
        }
    }

    /// After the open folder changes: reset search, show it in the tree, report it.
    fn opened(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.renaming = None;
        self.search
            .update(cx, |search, cx| search.set_value("", window, cx));
        for depth in 1..self.path.len() {
            self.expanded.insert(path_id(&self.path[..depth]));
        }
        self.sync_tree(cx);
        self.select_first(cx);
        cx.emit(ExplorerEvent::Navigate(self.path()));
    }

    /// Rebuild the tree's folders and select the open one.
    fn sync_tree(&mut self, cx: &mut Context<Self>) {
        let items = vec![self.tree_item(&self.root, self.root.name.clone())];
        let current = path_id(&self.path);
        self.tree.update(cx, |tree, cx| {
            tree.set_items(items, cx);
            let ix = tree.index_of(&current);
            tree.set_selected_index(ix, cx);
        });
    }

    fn tree_item(&self, entry: &Entry, id: SharedString) -> TreeItem {
        let folders = entry.children.iter().flatten().filter(|c| c.is_folder());
        let children: Vec<TreeItem> = folders
            .map(|c| self.tree_item(c, format!("{id}/{}", c.name).into()))
            .collect();
        TreeItem::new(id.clone(), entry.name.clone())
            .expanded(self.expanded.contains(&id))
            .children(children)
    }

    // -- Selection ----------------------------------------------------------

    fn select_only(&mut self, name: Option<SharedString>, cx: &mut Context<Self>) {
        self.selected = name.iter().cloned().collect();
        self.lead = name;
        self.reveal_lead(cx);
        cx.notify();
    }

    fn select_first(&mut self, cx: &mut Context<Self>) {
        let first = self.entries(cx).first().map(|e| e.name.clone());
        self.select_only(first, cx);
    }

    /// Move the lead by `delta` rows (or tiles), adding to the selection if `extend`.
    fn move_lead(&mut self, delta: isize, extend: bool, cx: &mut Context<Self>) {
        if self.renaming.is_some() {
            return;
        }
        let names = self.visible_names(cx);
        if names.is_empty() {
            return;
        }
        let current = self
            .lead
            .as_ref()
            .and_then(|lead| names.iter().position(|n| n == lead));
        let next = match current {
            Some(ix) => (ix as isize + delta).clamp(0, names.len() as isize - 1) as usize,
            None => 0,
        };
        let name = names[next].clone();
        if extend {
            if !self.selected.contains(&name) {
                self.selected.push(name.clone());
            }
            self.lead = Some(name);
            self.reveal_lead(cx);
            cx.notify();
        } else {
            self.select_only(Some(name), cx);
        }
    }

    /// Tiles per row in grid view.
    // shortcut: derived from the window width, not the list's measured width; measure the list if you change the layout.
    fn grid_columns(&self, window: &Window) -> isize {
        let width = f32::from(window.viewport_size().width) - SIDEBAR_WIDTH - 16.;
        (width / TILE_WIDTH).floor().max(1.) as isize
    }

    fn reveal_lead(&self, cx: &App) {
        let names = self.visible_names(cx);
        if let Some(ix) = self
            .lead
            .as_ref()
            .and_then(|lead| names.iter().position(|n| n == lead))
        {
            self.list_scroll.scroll_to_item(ix);
        }
    }

    fn click_entry(
        &mut self,
        name: SharedString,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.list_focus, cx);
        if event.button == MouseButton::Right {
            if !self.selected.contains(&name) {
                self.select_only(Some(name), cx);
            }
            return;
        }
        if event.modifiers.secondary(cx) {
            if let Some(ix) = self.selected.iter().position(|n| n == &name) {
                self.selected.remove(ix);
            } else {
                self.selected.push(name.clone());
            }
            self.lead = Some(name);
        } else if event.modifiers.shift {
            let names = self.visible_names(cx);
            let pos = |n: &SharedString| names.iter().position(|x| x == n);
            let (Some(a), Some(b)) = (self.lead.as_ref().and_then(pos), pos(&name)) else {
                return self.select_only(Some(name), cx);
            };
            self.selected = names[a.min(b)..=a.max(b)].to_vec();
        } else {
            self.select_only(Some(name.clone()), cx);
            if event.click_count == 2 {
                self.open(name, window, cx);
            }
        }
        cx.notify();
    }

    /// Type a letter to jump to the next entry that starts with it.
    fn type_to_select(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        let Some(ch) = keystroke
            .key_char
            .as_ref()
            .filter(|c| c.chars().count() == 1)
        else {
            return;
        };
        if keystroke.modifiers.control || keystroke.modifiers.alt || keystroke.modifiers.platform {
            return;
        }
        let ch = ch.to_lowercase();
        let names = self.visible_names(cx);
        let start = self
            .lead
            .as_ref()
            .and_then(|lead| names.iter().position(|n| n == lead))
            .map_or(0, |ix| ix + 1);
        let hit = (0..names.len())
            .map(|i| &names[(start + i) % names.len()])
            .find(|n| n.to_lowercase().starts_with(&ch));
        if let Some(name) = hit.cloned() {
            self.select_only(Some(name), cx);
            cx.stop_propagation();
        }
    }

    // -- Commands -----------------------------------------------------------

    fn open(&mut self, name: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        let Some(entry) = self.entries(cx).into_iter().find(|e| e.name == name) else {
            return;
        };
        if entry.is_folder() {
            let mut path = self.path.clone();
            path.push(name);
            self.go(path, window, cx);
        } else {
            cx.emit(ExplorerEvent::OpenFile(self.full_path(&name)));
        }
    }

    fn open_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Enter in the rename input reaches the list too; the input handles it.
        if self.renaming.is_some() {
            return;
        }
        if let [name] = self.selected.as_slice() {
            self.open(name.clone(), window, cx);
        }
    }

    fn start_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.renaming.is_some() {
            return;
        }
        let [name] = self.selected.as_slice() else {
            return;
        };
        let name = name.clone();
        let input = cx.new(|cx| InputState::new(window, cx).default_value(name.clone()));
        // Select the name without its extension, so typing keeps ".md".
        let stem = match name.rfind('.') {
            Some(ix) if ix > 0 => ix,
            _ => name.len(),
        };
        input.update(cx, |input, cx| {
            input.set_selected_range(0..stem, cx);
            input.focus(window, cx);
        });
        let subscription =
            cx.subscribe_in(&input, window, |this, _, event, window, cx| match event {
                InputEvent::PressEnter { .. } => this.finish_rename(true, window, cx),
                InputEvent::Blur => this.finish_rename(true, window, cx),
                _ => {}
            });
        self._subscriptions.push(subscription);
        self.renaming = Some((name, input));
        cx.notify();
    }

    /// Save or drop the name being edited. A name that is empty or taken is dropped.
    fn finish_rename(&mut self, save: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some((from, input)) = self.renaming.take() else {
            return;
        };
        let to: SharedString = input.read(cx).value().trim().to_string().into();
        let taken = self
            .folder()
            .and_then(|f| f.children.as_ref())
            .is_some_and(|c| c.iter().any(|e| e.name == to));
        if save && !to.is_empty() && to != from && !taken {
            if let Some(entry) = self
                .folder_mut()
                .and_then(|c| c.iter_mut().find(|e| e.name == from))
            {
                entry.name = to.clone();
            }
            let event = ExplorerEvent::Rename {
                from: self.full_path(&from),
                to: self.full_path(&to),
            };
            let old: SharedString = self.full_path(&from).into();
            if self.expanded.remove(&old) {
                self.expanded.insert(self.full_path(&to).into());
            }
            self.sync_tree(cx);
            self.select_only(Some(to), cx);
            cx.emit(event);
        }
        window.focus(&self.list_focus, cx);
        cx.notify();
    }

    fn new_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(children) = self.folder_mut() else {
            return;
        };
        let mut name = String::from("New folder");
        let mut n = 2;
        while children.iter().any(|e| e.name == name) {
            name = format!("New folder {n}");
            n += 1;
        }
        children.push(Entry::folder(&name, "Just now", Vec::new()));
        cx.emit(ExplorerEvent::CreateFolder(self.full_path(&name)));
        self.search
            .update(cx, |search, cx| search.set_value("", window, cx));
        self.sync_tree(cx);
        self.select_only(Some(name.into()), cx);
        self.start_rename(window, cx);
    }

    fn confirm_delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected.is_empty() || self.renaming.is_some() || window.has_active_dialog(cx) {
            return;
        }
        let title = match self.selected.as_slice() {
            [name] => format!("Delete \u{201c}{name}\u{201d}?"),
            names => format!("Delete {} items?", names.len()),
        };
        let view = cx.entity().downgrade();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let view = view.clone();
            alert
                .title(title.clone())
                .description(
                    "Your app decides whether this moves to the trash or deletes for good.",
                )
                .confirm()
                .ok_text("Delete")
                .ok_variant(gpui_kit::component::button::ButtonVariant::Danger)
                .on_ok(move |_, window, cx| {
                    _ = view.update(cx, |this, cx| this.delete_selected(window, cx));
                    true
                })
        });
    }

    fn delete_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paths = self.selected_paths();
        let names = std::mem::take(&mut self.selected);
        if let Some(children) = self.folder_mut() {
            children.retain(|e| !names.contains(&e.name));
        }
        let message = match names.as_slice() {
            [name] => format!("Deleted {name}"),
            _ => format!("Deleted {} items", names.len()),
        };
        window.push_notification(Notification::new().message(message), cx);
        self.sync_tree(cx);
        self.select_first(cx);
        window.focus(&self.list_focus, cx);
        cx.emit(ExplorerEvent::Delete(paths));
    }

    fn copy_path(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paths = if self.selected.is_empty() {
            vec![self.path()]
        } else {
            self.selected_paths()
        };
        self.copy_paths(paths, window, cx);
    }

    fn copy_paths(&mut self, paths: Vec<String>, window: &mut Window, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(paths.join("\n")));
        window.push_notification(Notification::new().message("Path copied"), cx);
        cx.emit(ExplorerEvent::CopyPath(paths));
    }

    fn set_view(&mut self, view: ViewMode, cx: &mut Context<Self>) {
        self.view = view;
        cx.notify();
    }

    fn sort_by(&mut self, key: SortKey, cx: &mut Context<Self>) {
        self.ascending = self.sort != key || !self.ascending;
        self.sort = key;
        cx.notify();
    }

    /// Swap the breadcrumb for a text box holding the path, all selected.
    fn edit_address(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = cx.new(|cx| InputState::new(window, cx).default_value(self.path()));
        input.update(cx, |input, cx| {
            input.focus(window, cx);
            input.select_all(window, cx);
        });
        let subscription =
            cx.subscribe_in(&input, window, |this, _, event, window, cx| match event {
                InputEvent::PressEnter { .. } => this.submit_address(window, cx),
                InputEvent::Blur => this.close_address(cx),
                _ => {}
            });
        self._subscriptions.push(subscription);
        self.address = Some(input);
        cx.notify();
    }

    fn close_address(&mut self, cx: &mut Context<Self>) {
        if self.address.take().is_some() {
            cx.notify();
        }
    }

    /// Open the typed path. It may start at the root ("Home/Pictures") or at the
    /// open folder ("Projects"), use / or \, and ignores case. A file opens too.
    fn submit_address(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(input) = &self.address else {
            return;
        };
        let text = input.read(cx).value().trim().to_string();
        let parts: Vec<&str> = text
            .split(['/', '\\'])
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .collect();
        let (mut entry, mut path, rest) = match parts.split_first() {
            Some((first, rest)) if first.eq_ignore_ascii_case(&self.root.name) => {
                (&self.root, vec![self.root.name.clone()], rest)
            }
            _ => match self.folder() {
                Some(folder) => (folder, self.path.clone(), parts.as_slice()),
                None => return,
            },
        };
        for part in rest {
            let found = entry
                .children
                .iter()
                .flatten()
                .find(|c| c.name.eq_ignore_ascii_case(part));
            let Some(child) = found else {
                let message = format!("Can't find \"{text}\"");
                window.push_notification(Notification::new().message(message), cx);
                return;
            };
            entry = child;
            path.push(child.name.clone());
        }
        let file = if entry.is_folder() { None } else { path.pop() };
        self.address = None;
        window.focus(&self.list_focus, cx);
        self.go(path, window, cx);
        if let Some(name) = file {
            cx.emit(ExplorerEvent::OpenFile(self.full_path(&name)));
            self.select_only(Some(name), cx);
        }
        cx.notify();
    }

    fn cancel_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.address.is_some() {
            self.close_address(cx);
            window.focus(&self.list_focus, cx);
        } else if self.renaming.is_some() {
            self.finish_rename(false, window, cx);
        } else {
            window.focus(&self.list_focus, cx);
        }
    }

    // -- Rendering ----------------------------------------------------------

    fn render_title_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        TitleBar::new().child(
            h_flex()
                .gap_2()
                .text_sm()
                .child(Icon::new(IconName::Folder).text_color(cx.theme().info))
                .child(div().font_medium().child("Files")),
        )
    }

    fn render_toolbar(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity().downgrade();
        let crumbs = self.path.iter().enumerate().map(|(depth, name)| {
            let target = self.path[..=depth].to_vec();
            let view = view.clone();
            BreadcrumbItem::new(name.clone()).on_click(move |_, window, cx| {
                let target = target.clone();
                _ = view.update(cx, |this, cx| this.go(target, window, cx));
            })
        });
        let hint = |action: &dyn gpui_kit::Action| {
            gpui_kit::component::kbd::Kbd::binding_for_action(action, Some(KEY_CONTEXT), window)
                .map(|kbd| kbd.into_any_element())
        };
        h_flex()
            .h(px(44.))
            .px_2()
            .gap_1()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                Button::new("back")
                    .ghost()
                    .small()
                    .icon(IconName::ArrowLeft)
                    .tooltip("Back")
                    .disabled(self.back.is_empty())
                    .on_click(cx.listener(|this, _, window, cx| this.go_back(window, cx))),
            )
            .child(
                Button::new("forward")
                    .ghost()
                    .small()
                    .icon(IconName::ArrowRight)
                    .tooltip("Forward")
                    .disabled(self.forward.is_empty())
                    .on_click(cx.listener(|this, _, window, cx| this.go_forward(window, cx))),
            )
            .child(
                Button::new("up")
                    .ghost()
                    .small()
                    .icon(IconName::ArrowUp)
                    .tooltip("Up one folder")
                    .disabled(self.path.len() < 2)
                    .on_click(cx.listener(|this, _, window, cx| this.go_up(window, cx))),
            )
            .child(self.render_address(crumbs, cx))
            .child(
                Button::new("new-folder")
                    .ghost()
                    .small()
                    .icon(IconName::Plus)
                    .tooltip("New folder")
                    .on_click(cx.listener(|this, _, window, cx| this.new_folder(window, cx))),
            )
            .child(
                Button::new("list-view")
                    .ghost()
                    .small()
                    .icon(IconName::Menu)
                    .tooltip("List view")
                    .selected(self.view == ViewMode::List)
                    .on_click(cx.listener(|this, _, _, cx| this.set_view(ViewMode::List, cx))),
            )
            .child(
                Button::new("grid-view")
                    .ghost()
                    .small()
                    .icon(IconName::LayoutDashboard)
                    .tooltip("Grid view")
                    .selected(self.view == ViewMode::Grid)
                    .on_click(cx.listener(|this, _, _, cx| this.set_view(ViewMode::Grid, cx))),
            )
            .child(
                div().w(px(200.)).key_context(EDIT_CONTEXT).child(
                    Input::new(&self.search)
                        .small()
                        .aria_label("Search this folder")
                        .prefix(Icon::new(IconName::Search).small())
                        .suffix(div().children(hint(&FocusSearch))),
                ),
            )
    }

    /// The breadcrumb, or a text box after a click on its empty space or Ctrl+L.
    fn render_address(
        &self,
        crumbs: impl IntoIterator<Item = BreadcrumbItem>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let bar = h_flex().flex_1().min_w_0().h(px(30.)).mx_1();
        if let Some(input) = &self.address {
            return bar
                .key_context(EDIT_CONTEXT)
                .child(Input::new(input).small().aria_label("Address"));
        }
        bar.pl_2()
            .pr_0p5()
            .overflow_hidden()
            .border_1()
            .border_color(cx.theme().border)
            .rounded(cx.theme().radius)
            .child(Breadcrumb::new().children(crumbs))
            .child(
                // The empty space after the folders: click it to type a path.
                div()
                    .id("address-space")
                    .flex_1()
                    .h_full()
                    .cursor_text()
                    .on_click(cx.listener(|this, _, window, cx| this.edit_address(window, cx))),
            )
            .child(
                Button::new("copy-folder-path")
                    .ghost()
                    .xsmall()
                    .icon(IconName::Copy)
                    .tooltip("Copy folder path")
                    .on_click(cx.listener(|this, _, window, cx| {
                        let path = this.path();
                        this.copy_paths(vec![path], window, cx);
                    })),
            )
    }

    fn render_tree(&self, cx: &mut Context<Self>) -> impl IntoElement {
        tree(&self.tree, |ix, entry, _selected, _, cx| {
            let chevron = if entry.item().children.is_empty() {
                div().size_4().into_any_element()
            } else if entry.is_expanded() {
                Icon::new(IconName::ChevronDown).xsmall().into_any_element()
            } else {
                Icon::new(IconName::ChevronRight)
                    .xsmall()
                    .into_any_element()
            };
            ListItem::new(ix)
                .w_full()
                .text_sm()
                .rounded(cx.theme().radius)
                .py_0p5()
                .px_2()
                .pl(px(14.) * entry.depth() + px(6.))
                .child(
                    h_flex()
                        .gap_1p5()
                        .child(chevron)
                        .child(Icon::new(IconName::Folder).text_color(cx.theme().info))
                        .child(entry.item().label.clone()),
                )
        })
        .text_sm()
        .p_1()
        .w(px(SIDEBAR_WIDTH))
        .flex_none()
        .h_full()
        .bg(cx.theme().sidebar)
        .text_color(cx.theme().sidebar_foreground)
        .border_r_1()
        .border_color(cx.theme().sidebar_border)
    }

    fn render_columns(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let column = |key: SortKey, label: &'static str, cx: &mut Context<Self>| {
            let active = self.sort == key;
            let icon = if self.ascending {
                IconName::SortAscending
            } else {
                IconName::SortDescending
            };
            Button::new(label)
                .ghost()
                .xsmall()
                .label(label)
                .when(active, |this| this.icon(Icon::new(icon)).font_medium())
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.sort_by(key, cx);
                    window.focus(&this.list_focus, cx);
                }))
        };
        h_flex()
            .h(px(30.))
            .px(px(7.))
            .gap_2()
            .flex_none()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .border_b_1()
            .border_color(cx.theme().border)
            .child(h_flex().flex_1().child(column(SortKey::Name, "Name", cx)))
            .child(
                h_flex()
                    .w(px(140.))
                    .child(column(SortKey::Modified, "Modified", cx)),
            )
            .child(h_flex().w(px(80.)).child(column(SortKey::Size, "Size", cx)))
            .child(h_flex().w(px(80.)).child(column(SortKey::Kind, "Kind", cx)))
    }

    fn render_name(&self, entry: &Entry) -> AnyElement {
        match &self.renaming {
            Some((name, input)) if name == &entry.name => div()
                .flex_1()
                .key_context(EDIT_CONTEXT)
                .child(Input::new(input).xsmall().aria_label("New name"))
                .into_any_element(),
            _ => div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(entry.name.clone())
                .into_any_element(),
        }
    }

    fn entry_icon(entry: &Entry, cx: &App) -> Icon {
        if entry.is_folder() {
            Icon::new(IconName::Folder).text_color(cx.theme().info)
        } else {
            Icon::new(IconName::File).text_color(cx.theme().muted_foreground)
        }
    }

    fn render_entries(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let entries = self.entries(cx);
        if entries.is_empty() {
            let query = self.search.read(cx).value();
            let (title, hint) = if query.is_empty() {
                (
                    "This folder is empty".to_string(),
                    "Create a folder with the + button.".to_string(),
                )
            } else {
                (
                    "No matches".to_string(),
                    format!("Nothing here matches \u{201c}{query}\u{201d}."),
                )
            };
            return v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .gap_1()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(
                    div()
                        .text_base()
                        .font_semibold()
                        .text_color(cx.theme().foreground)
                        .child(title),
                )
                .child(hint)
                .into_any_element();
        }
        let focused = self.list_focus.contains_focused(window, cx);
        let rows = entries.into_iter().map(|entry| {
            let name = entry.name.clone();
            let selected = self.selected.contains(&name);
            let on_mouse = || {
                let name = name.clone();
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    this.click_entry(name.clone(), event, window, cx);
                    if event.button == MouseButton::Left {
                        cx.stop_propagation();
                    }
                })
            };
            let base = match self.view {
                ViewMode::List => h_flex()
                    .id(SharedString::from(format!("entry-{name}")))
                    .h(px(30.))
                    .px_2()
                    .gap_2()
                    .text_sm()
                    .child(Self::entry_icon(entry, cx).small())
                    .child(self.render_name(entry))
                    .child(
                        div()
                            .w(px(140.))
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(entry.modified.clone()),
                    )
                    .child(
                        div()
                            .w(px(80.))
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(entry.size_label()),
                    )
                    .child(
                        div()
                            .w(px(80.))
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(entry.kind()),
                    ),
                ViewMode::Grid => v_flex()
                    .id(SharedString::from(format!("entry-{name}")))
                    .w(px(TILE_WIDTH - 4.))
                    .h(px(96.))
                    .p_2()
                    .gap_1p5()
                    .items_center()
                    .text_xs()
                    .text_center()
                    .child(Self::entry_icon(entry, cx).size_8())
                    .child(self.render_name(entry)),
            };
            base.rounded(cx.theme().radius)
                .when(selected, |this| this.bg(cx.theme().list_active))
                .when(!selected, |this| {
                    this.hover(|this| this.bg(cx.theme().list_hover))
                })
                // Always bordered, so selecting a row does not shift it.
                .border_1()
                .border_color(if selected && focused {
                    cx.theme().list_active_border
                } else {
                    gpui_kit::transparent_black()
                })
                .on_mouse_down(MouseButton::Left, on_mouse())
                .on_mouse_down(MouseButton::Right, on_mouse())
                .into_any_element()
        });
        let container = match self.view {
            ViewMode::List => v_flex().p_1(),
            ViewMode::Grid => h_flex().flex_wrap().content_start().gap_1().p_2(),
        };
        container
            .id("entries")
            .size_full()
            // A click on empty space clears the selection (rows stop their own clicks).
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    window.focus(&this.list_focus, cx);
                    this.select_only(None, cx);
                }),
            )
            .track_scroll(&self.list_scroll)
            .overflow_y_scroll()
            .children(rows)
            .into_any_element()
    }

    fn render_list(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity().downgrade();
        let list_focus = self.list_focus.clone();
        v_flex()
            .id("file-list")
            .key_context(LIST_CONTEXT)
            .track_focus(&self.list_focus)
            .flex_1()
            .min_w_0()
            .h_full()
            .on_action(cx.listener(|this, _: &SelectPrevious, window, cx| {
                let step = if this.view == ViewMode::Grid {
                    this.grid_columns(window)
                } else {
                    1
                };
                this.move_lead(-step, false, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectNext, window, cx| {
                let step = if this.view == ViewMode::Grid {
                    this.grid_columns(window)
                } else {
                    1
                };
                this.move_lead(step, false, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectLeft, _, cx| {
                if this.view == ViewMode::Grid {
                    this.move_lead(-1, false, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &SelectRight, _, cx| {
                if this.view == ViewMode::Grid {
                    this.move_lead(1, false, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &ExtendPrevious, _, cx| this.move_lead(-1, true, cx)))
            .on_action(cx.listener(|this, _: &ExtendNext, _, cx| this.move_lead(1, true, cx)))
            .on_action(
                cx.listener(|this, _: &SelectFirst, _, cx| {
                    this.move_lead(isize::MIN / 2, false, cx)
                }),
            )
            .on_action(
                cx.listener(|this, _: &SelectLast, _, cx| {
                    this.move_lead(isize::MAX / 2, false, cx)
                }),
            )
            .on_action(cx.listener(|this, _: &SelectAll, _, cx| {
                this.selected = this.visible_names(cx);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &Open, window, cx| this.open_selected(window, cx)))
            .on_action(cx.listener(|this, _: &Rename, window, cx| this.start_rename(window, cx)))
            .on_action(cx.listener(|this, _: &Delete, window, cx| this.confirm_delete(window, cx)))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                if this.renaming.is_none() {
                    this.type_to_select(event, cx);
                }
            }))
            .when(self.view == ViewMode::List, |this| {
                this.child(self.render_columns(cx))
            })
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(self.render_entries(window, cx)),
            )
            // On the focused list itself, so Shift+F10 opens it too.
            .context_menu(move |menu, _, cx| build_menu(&view, &list_focus, menu, cx))
    }

    fn render_status(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let count = self.entries(cx).len();
        let items = if count == 1 {
            "1 item".to_string()
        } else {
            format!("{count} items")
        };
        let selection = match self.selected.as_slice() {
            [] => String::new(),
            [name] => {
                let size = self
                    .entries(cx)
                    .into_iter()
                    .find(|e| &e.name == name)
                    .map(|e| e.size_label())
                    .unwrap_or_default();
                format!("{name} \u{b7} {size}")
            }
            names => format!("{} selected", names.len()),
        };
        h_flex()
            .h(px(28.))
            .px_3()
            .flex_none()
            .justify_between()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .bg(cx.theme().sidebar)
            .border_t_1()
            .border_color(cx.theme().border)
            .child(items)
            .child(selection)
    }
}

/// The context menu: actions for the selection, or for the folder if nothing is selected.
fn build_menu(
    view: &gpui_kit::WeakEntity<FileExplorer>,
    list_focus: &FocusHandle,
    menu: PopupMenu,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let Some(view) = view.upgrade() else {
        return menu;
    };
    let this = view.read(cx);
    let menu = menu.action_context(list_focus.clone());
    if this.selected.is_empty() {
        let (label, action): (&str, Box<dyn gpui_kit::Action>) = match this.view {
            ViewMode::List => ("Grid view", Box::new(GridView)),
            ViewMode::Grid => ("List view", Box::new(ListView)),
        };
        return menu
            .menu_with_icon("New folder", IconName::Plus, Box::new(NewFolder))
            .menu(label, action);
    }
    let single = this.selected.len() == 1;
    menu.menu_with_disabled("Open", Box::new(Open), !single)
        .menu_with_disabled("Rename", Box::new(Rename), !single)
        .menu_with_icon("Copy path", IconName::Copy, Box::new(CopyPath))
        .separator()
        .item(
            PopupMenuItem::new("Delete")
                .icon(IconName::Delete)
                .action(Box::new(Delete))
                .danger(),
        )
}

fn path_id(path: &[SharedString]) -> SharedString {
    path.join("/").into()
}

impl Render for FileExplorer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .id("file-explorer")
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &GoBack, window, cx| this.go_back(window, cx)))
            .on_action(cx.listener(|this, _: &GoForward, window, cx| this.go_forward(window, cx)))
            .on_action(cx.listener(|this, _: &GoUp, window, cx| this.go_up(window, cx)))
            .on_action(cx.listener(|this, _: &NewFolder, window, cx| this.new_folder(window, cx)))
            .on_action(cx.listener(|this, _: &FocusSearch, window, cx| {
                this.search.update(cx, |search, cx| {
                    search.focus(window, cx);
                    search.select_all(window, cx);
                });
            }))
            .on_action(cx.listener(|this, _: &ListView, _, cx| this.set_view(ViewMode::List, cx)))
            .on_action(cx.listener(|this, _: &GridView, _, cx| this.set_view(ViewMode::Grid, cx)))
            .on_action(cx.listener(|this, _: &CopyPath, window, cx| this.copy_path(window, cx)))
            .on_action(
                cx.listener(|this, _: &EditAddress, window, cx| this.edit_address(window, cx)),
            )
            .on_action(cx.listener(|this, _: &CancelEdit, window, cx| this.cancel_edit(window, cx)))
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(self.render_title_bar(cx))
            .child(self.render_toolbar(window, cx))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    // The tree keeps its own focus handle; this puts it in the Tab order.
                    .child(
                        div()
                            .h_full()
                            .track_focus(&self.tree.focus_handle(cx).tab_stop(true))
                            .child(self.render_tree(cx)),
                    )
                    .child(self.render_list(window, cx)),
            )
            .child(self.render_status(cx))
    }
}
