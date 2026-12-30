//! How wide the tabs of a group are, and which of them find room.

/// No tab gets narrower than this, in points.
const LEAST: f32 = 54.0;

pub struct Fit {
    /// The tabs that are shown, by their place in the group, and their widths.
    pub tabs: Vec<(usize, f32)>,
    /// Whether the button that lists all tabs is needed.
    pub listed: bool,
}

/// Shares `room` among tabs of `natural` widths. Tabs shrink to [`LEAST`];
/// when that is not enough the last ones are left out, but never the one in
/// `front`, and a button of width `button` lists them all.
pub fn fit(natural: &[f32], room: f32, button: f32, front: usize) -> Fit {
    let every: Vec<usize> = (0..natural.len()).collect();
    if natural.iter().sum::<f32>() <= room {
        let tabs = every.iter().map(|&i| (i, natural[i])).collect();
        return Fit {
            tabs,
            listed: false,
        };
    }
    let least = |i: usize| natural[i].min(LEAST);
    let sum = |tabs: &[usize], w: &dyn Fn(usize) -> f32| tabs.iter().map(|&i| w(i)).sum::<f32>();
    let mut shown = every;
    let mut listed = false;
    while shown.len() > 1 && sum(&shown, &least) > room - if listed { button } else { 0.0 } {
        listed = true;
        if sum(&shown, &least) <= room - button {
            break;
        }
        let last = shown.iter().rposition(|&i| i != front);
        shown.remove(last.unwrap_or(shown.len() - 1));
    }
    let room = room - if listed { button } else { 0.0 };
    let (low, high) = (sum(&shown, &least), sum(&shown, &|i| natural[i]));
    let t = ((room - low) / (high - low).max(0.01)).clamp(0.0, 1.0);
    let tabs = shown
        .iter()
        .map(|&i| (i, least(i) + (natural[i] - least(i)) * t))
        .collect();
    Fit { tabs, listed }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_that_fit_keep_their_width() {
        let f = fit(&[40.0, 60.0], 120.0, 22.0, 0);
        assert_eq!(f.tabs, vec![(0, 40.0), (1, 60.0)]);
        assert!(!f.listed);
    }

    #[test]
    fn tabs_shrink_together_before_any_is_left_out() {
        let f = fit(&[80.0, 100.0, 40.0], 180.0, 22.0, 0);
        assert_eq!(f.tabs.len(), 3);
        assert!(!f.listed);
        let all: f32 = f.tabs.iter().map(|t| t.1).sum();
        assert!((all - 180.0).abs() < 0.01, "{all}");
        assert!((f.tabs[2].1 - 40.0).abs() < 0.01);
    }

    #[test]
    fn the_last_tabs_go_to_the_list_but_not_the_one_in_front() {
        let f = fit(&[80.0; 5], 200.0, 22.0, 4);
        let shown: Vec<usize> = f.tabs.iter().map(|t| t.0).collect();
        assert_eq!(shown, vec![0, 1, 4]);
        assert!(f.listed);
        let all: f32 = f.tabs.iter().map(|t| t.1).sum();
        assert!(all <= 178.0 + 0.01);
        assert!(f.tabs.iter().all(|t| t.1 >= LEAST - 0.01));
    }
}
