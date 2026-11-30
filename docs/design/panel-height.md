# Resizing the assistant's panel

Asked for on 2026-11-30: grab the top of the assistant's panel, where its
header says ✦ Flow AI, and drag it to make the panel taller or shorter
("mouse grab the top of the Flow Ai section to make it bigger"). Backlogged
the same day (`9074cc2`), and started on the user's word. Until then the
panel always took 42% of the window's height and nothing changed it.

## Its height

- **A share of the window**, `window.panel_height`, in percent: 42 at
  first, which is what it always was, so nobody's panel changes until
  they drag it. A share rather than a height in points or rows, so the
  panel keeps its proportion as the window resizes, as it always did, and
  `Layout::size_for_part` (Fit window to) still finds a window by halving.
- **Its range** is 20% to 80% (`settings::PANEL_HEIGHT`), whole percents.
  `Layout::compute` takes it through `Around::panel_height` (whose
  `Default` is `ui::PANEL_HEIGHT`, 42) in place of the 0.42 it had, then
  holds the panel to the same least and most as before: at least 190
  points, and never so tall that the terminal has less than 140 points.
  A value that isn't a number reads as 42.
- **Under `window`**, beside `window.tab_sidebar_width`, since it's the
  window's layout; so `flow-settings` may set it, within its range, as it
  may the sidebar's width (`ai` is closed to programs).

## Dragging its top edge

- **Where:** a strip along the panel's top edge (`Hit::PanelEdge`), from 5
  points above it to 4 below, inside its rounded corners. It's pushed last
  in `draw_panel`, so it wins over the header's own hits only there: the
  header's words start 10 points down, and its Stop button 8. Over it the
  pointer is a north-south resize arrow.
- **A press** starts the drag (`App::dragging_panel`); **a double click**
  puts the panel back to 42%, as a double click on a split's divider
  evens it.
- **As it's dragged**, `ui::panel_height_at` works out the share from the
  pointer: the panel's foot stays where it is, its height is the foot less
  the pointer, held to the layout's least and most, as a percent of the
  window, within 20% to 80%, rounded. Where that changes, the config takes
  it, the layout is worked out again and the tab in front's shells are
  resized (`relayout_front`), as the pinned sidebar's edge does
  (`drag_sidebar_edge`).
- **Let go**, every tab's shells are resized (`relayout`) and the config
  is saved (`panel_edge_let_go`), as `sidebar_edge_let_go` does.
- Dragged past its least or most, it stops there; it never closes the
  panel.

## Settings

- General's **Assistant's panel** row, after the tab sidebar's, a slider
  from 20% to 80% saying "42%" (`SettingId::PanelHeight`,
  `settings.panel_height`). Its hint says the top edge drags it and a
  double click puts it back. It's there whether the panel is open or not.
- Settings' search finds it by its words and its key, as every row.

## Left out

- **Keys to resize it.** Settings' slider has the keys (the arrows on its
  row), which is how the keyboard and readers reach it.
- **A splitter for readers.** The pinned sidebar's edge has none either;
  readers get the slider in Settings.
- **Dragging it down to close it.** Esc and the assistant's key close it.

## Snapshots

- `panel-height.png`: the main window's picture again, the panel at 70%
  of the window, as dragging its top edge leaves it (after `main.png`).

## Tests

- `Layout::compute` at 20%, 42% and 80% in a tall window, and at 80% in a
  short one (the terminal keeps its 140 points); `Around::default` laying
  out as before.
- `panel_height_at`: the pointer at the panel's own top gives back its
  share; above and below it, more and less; far past either end, the
  range's ends; a layout without the panel, none.
- Settings' `takes` gives `window.panel_height` its range, as every
  slider's key.
