//! Sharing a column's height between its groups, and dragging the border
//! between two of them.

use super::layout::{Group, MIN_BODY, PanelId};

/// The row of tabs at the top of a group, and the border below a group.
pub const STRIP: f32 = 26.0;
pub const GAP: f32 = 4.0;

/// The lowest the Layers panel gets, so that two layers always show between
/// its settings and its buttons.
const MIN_LAYERS: f32 = 256.0;

/// The lowest `group` gets while it is open.
fn least(group: &Group) -> f32 {
    match group.active() {
        Some(PanelId::Layers) => MIN_LAYERS,
        _ => MIN_BODY,
    }
}

/// The height of each group, tabs included, in a column `room` points high.
/// Open groups share what the folded ones leave in proportion to the height
/// they would like, and never go below what they need at least; then the total is
/// more than `room` and the column scrolls.
pub fn share(groups: &[Group], room: f32) -> Vec<f32> {
    let bars = groups.len() as f32 * STRIP + groups.len().saturating_sub(1) as f32 * GAP;
    let mut left = (room - bars).max(0.0);
    let want = |g: &Group| g.height.max(least(g));
    let mut body: Vec<Option<f32>> = groups.iter().map(|g| g.collapsed.then_some(0.0)).collect();
    loop {
        let open: f32 = groups
            .iter()
            .zip(&body)
            .filter(|(_, b)| b.is_none())
            .map(|(g, _)| want(g))
            .sum();
        if open <= 0.0 {
            break;
        }
        let scale = left / open;
        // Any that would be too low take the minimum; the rest share again.
        let small = groups
            .iter()
            .zip(&body)
            .position(|(g, b)| b.is_none() && want(g) * scale < least(g));
        match small {
            Some(i) => {
                let low = least(&groups[i]);
                body[i] = Some(low);
                left = (left - low).max(0.0);
            }
            None => {
                for (g, b) in groups.iter().zip(&mut body) {
                    b.get_or_insert(want(g) * scale);
                }
                break;
            }
        }
    }
    body.into_iter().map(|b| STRIP + b.unwrap_or(0.0)).collect()
}

/// Moves the border below group `above` down by `by`: the nearest open group
/// above it grows by what the nearest open group below it loses. Returns
/// false if there is nothing on one of the two sides to resize.
pub fn drag_border(groups: &mut [Group], room: f32, above: usize, by: f32) -> bool {
    let now = share(groups, room);
    let open = |i: &usize| !groups[*i].collapsed;
    let (Some(a), Some(b)) = (
        (0..=above.min(groups.len().saturating_sub(1)))
            .rev()
            .find(open),
        (above + 1..groups.len()).find(open),
    ) else {
        return false;
    };
    for (g, h) in groups.iter_mut().zip(&now).filter(|(g, _)| !g.collapsed) {
        g.height = h - STRIP;
    }
    let by = by.clamp(
        (least(&groups[a]) - groups[a].height).min(0.0),
        (groups[b].height - least(&groups[b])).max(0.0),
    );
    groups[a].height += by;
    groups[b].height -= by;
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn groups(heights: &[f32]) -> Vec<Group> {
        let one = |&h: &f32| Group::new(&[PanelId::Swatches], h);
        heights.iter().map(one).collect()
    }

    #[test]
    fn open_groups_fill_the_column_in_proportion() {
        let g = groups(&[100.0, 300.0]);
        let h = share(&g, 456.0);
        assert_eq!(h, vec![STRIP + 100.0, STRIP + 300.0]);
        let total: f32 = share(&g, 900.0).iter().sum::<f32>() + GAP;
        assert!((total - 900.0).abs() < 0.01);
    }

    #[test]
    fn a_folded_group_is_just_its_tabs_and_gives_its_room_away() {
        let mut g = groups(&[100.0, 300.0]);
        g[1].collapsed = true;
        let h = share(&g, 456.0);
        assert_eq!(h[1], STRIP);
        assert!((h[0] + h[1] + GAP - 456.0).abs() < 0.01);
        g[0].collapsed = true;
        assert_eq!(share(&g, 456.0), vec![STRIP, STRIP]);
    }

    #[test]
    fn nothing_goes_below_the_minimum_even_when_the_column_is_too_short() {
        let g = groups(&[10.0, 1000.0, 1000.0]);
        let h = share(&g, 400.0);
        assert_eq!(h[0], STRIP + MIN_BODY);
        assert!((h.iter().sum::<f32>() + 2.0 * GAP - 400.0).abs() < 0.01);
        let short = share(&g, 50.0);
        assert!(short.iter().all(|&v| v == STRIP + MIN_BODY));
    }

    #[test]
    fn layers_never_gets_so_low_that_no_layer_shows() {
        let mut g = groups(&[300.0; 4]);
        g.push(Group::new(&[PanelId::Layers], 80.0));
        let room = 5.0 * STRIP + 4.0 * GAP + 456.0;
        let h = share(&g, room);
        assert_eq!(h[4], STRIP + MIN_LAYERS);
        assert!(
            h[..4].iter().all(|&v| v == MIN_BODY + STRIP),
            "too short for all: {h:?}"
        );
        assert!(drag_border(&mut g, 2000.0, 3, 9000.0));
        assert_eq!(g[4].height, MIN_LAYERS);
    }

    #[test]
    fn the_border_moves_height_from_one_group_to_the_next() {
        let mut g = groups(&[200.0, 200.0, 200.0]);
        let room = 3.0 * (STRIP + 200.0) + 2.0 * GAP;
        assert!(drag_border(&mut g, room, 1, 50.0));
        let h: Vec<f32> = g.iter().map(|g| g.height).collect();
        assert_eq!(h, vec![200.0, 250.0, 150.0]);
        assert!(drag_border(&mut g, room, 1, 9000.0));
        assert_eq!(g[2].height, MIN_BODY, "stops at the minimum");
        // Over a folded group, the next open one gives way.
        g[1].collapsed = true;
        assert!(drag_border(&mut g, room, 0, -30.0));
        assert!(g[2].height > MIN_BODY);
        g[2].collapsed = true;
        assert!(!drag_border(&mut g, room, 0, 10.0));
    }
}
