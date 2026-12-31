//! What fits into the bars of the window. It knows no window: the widths of the letters are a table, so a test can say for
//! every width of a window that no button lies on another one. The window asks here what to show.

pub use quarter_shell::font::width;

/// The pages, as they stand in the bar.
pub const PAGES: [&str; 9] = ["Inspect", "Draw", "Assembly", "Check", "Calculations", "Standard parts", "Compare BOMs", "Drawing", "Stress"];
const MENUS: [&str; 4] = ["File", "Edit", "View", "Help"];
const GAP: f32 = 4.;
/// A button with a sign and no words, such as Undo.
pub const ICON: f32 = 28.;
/// The sign of the app with its room, before the name.
const HOME: f32 = 44.;
/// The shortest that a name gets before other things leave, and the longest.
const NAME: (f32, f32) = (90., 320.);
/// The edge at the left, our three window buttons, and the shadow that a window has on Linux. On a Mac it is less.
const EDGES: f32 = 10. + 142. + 22.;

/// Something at the right of the bar. `goes`: 0 stays, 1 leaves first, 2 after that. What leaves stands in a menu.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tool {
    pub wide: f32,
    pub goes: u8,
}

/// How wide the pages are with their words, and the gaps after them. The pages are tabs below the bar now: a window
/// that asks [`bar`] adds this, so the bar keeps their room for its tools.
pub fn pages_wide() -> f32 {
    PAGES.iter().map(|p| 41. + width(p, 13.) + GAP).sum::<f32>() + 10.
}

/// A button with a sign and words.
pub fn button(label: &str, goes: u8) -> Tool {
    Tool { wide: 44. + width(label, 12.5), goes }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bar {
    /// How wide the name may be. It ends in "…" when it needs more.
    pub name: f32,
    /// Tools with this number or a smaller one, but not 0, are left out.
    pub gone: u8,
    /// Only the page that is open has its name. The others have their sign, and the name when the pointer rests there.
    pub short: bool,
    /// What is left over. Below 0 something would lie on something else.
    pub left: f32,
}

/// First the name gets shorter, then tools leave that are in a menu too, then the pages lose their words.
pub fn bar(window: f32, name: &str, page: usize, tools: &[Tool]) -> Bar {
    let full = (width(name, 14.) + 2.).min(NAME.1);
    let least = full.min(NAME.0);
    let menus: f32 = MENUS.iter().map(|m| width(m, 13.) + 16.).sum();
    let needs = |gone: u8, short: bool| {
        let pages: f32 = PAGES.iter().enumerate().map(|(i, p)| if short && i != page { 35. } else { 41. + width(p, 13.) }).sum();
        let stay: Vec<f32> = tools.iter().filter(|t| t.goes == 0 || t.goes > gone).map(|t| t.wide).collect();
        // The name with its sign, the menus, a gap, the pages, the free room, the tools, the two buttons at the end, a gap.
        let things = 3 + PAGES.len() + 1 + stay.len() + 2;
        EDGES + HOME + menus + 10. + pages + stay.iter().sum::<f32>() + 2. * ICON + 2. + 6. + (things - 1) as f32 * GAP
    };
    let all = [(0, false), (1, false), (2, false), (2, true)];
    let (gone, short) = all.into_iter().find(|(g, s)| needs(*g, *s) + least <= window).unwrap_or((2, true));
    let room = window - needs(gone, short);
    let name = full.min(room).max(0.);
    Bar { name, gone, short, left: room - name }
}

/// Lines for the foot of a sketch: what to do now, and the keys for it.
pub const HINTS: [(&str, &str, &str); 24] = [
    ("second size", "Type the dimension, or click a second item.", "Enter to accept, Esc to cancel"),
    ("size", "Type a dimension, a formula, or the name of a value.", "Enter to accept, Esc to cancel"),
    ("drag", "Drag to the new position.", "X or Y locks the direction. Or type a dimension"),
    ("selected", "Add a constraint on the right.", "Shift+click to select more, Del to delete"),
    ("empty", "Select a tool above to start.", "L line, R rectangle, C circle"),
    ("select", "Drag a point, or select geometry.", "L line, C circle, D dimension, Enter to finish"),
    ("dimension second", "Click the second item: a point or a line.", "Esc to stop"),
    ("dimension", "Click a line or a circle, or two items.", "Esc to stop"),
    ("line 0", "Click the start point.", "Hold Ctrl to turn snapping off, Esc to stop"),
    ("line 1", "Click the end point.", "X horizontal, Y vertical. Or type a length"),
    ("rectangle 0", "Click the first corner.", "Hold Ctrl to turn snapping off, Esc to stop"),
    ("rectangle 1", "Click the opposite corner.", "Or type width, height and press Enter"),
    ("circle 0", "Click the center.", "Hold Ctrl to turn snapping off, Esc to stop"),
    ("circle 1", "Click to set the radius.", "Or type the radius and press Enter"),
    ("arc 0", "Click the start point of the arc.", "Esc to stop"),
    ("arc 1", "Click the end point.", "Esc to cancel"),
    ("arc 2", "Click a point on the arc.", "Or type the radius and press Enter"),
    ("slot 0", "Click the center of the first end.", "Esc to stop"),
    ("slot 1", "Click the center of the second end.", "Esc to cancel"),
    ("slot 2", "Click to set the width.", "Or type the end radius and press Enter"),
    ("edges", "Click an edge to fillet or chamfer it, or a face to sketch on it.", ""),
    ("measure", "Click a face to measure it, and a second one for the distance.", ""),
    ("hole", "Click a flat face to place the hole.", ""),
    ("none", "", ""),
];

pub fn hint(id: &str) -> (&'static str, &'static str) {
    HINTS.iter().find(|h| h.0 == id).map_or(("", ""), |h| (h.1, h.2))
}

/// Whether the keys have room at the foot beside what to do and the state. Half a line of them helps nobody, so it is all
/// or none.
pub fn keys_fit(room: f32, what: &str, keys: &str, state: &str) -> bool {
    24. + width(what, 13.) + 12. + width(keys, 12.) + 12. + width(state, 13.) <= room
}

/// How wide the middle of the drawing page is, between the panels at both sides.
pub fn middle(window: f32) -> f32 {
    window - 592.
}
