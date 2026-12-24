//! Window preferences must fit the scaled display, including WM chrome.
use crate::theme;
use gpui_kit::{px, size, Pixels, Size};
#[derive(Clone, Copy, Debug)]
pub struct WindowFit {
    pub initial: Size<Pixels>,
    pub minimum: Size<Pixels>,
    pub available: Size<Pixels>,
}

pub fn window_fit(visible: Size<Pixels>) -> WindowFit {
    fit_for_request(
        visible,
        canonical_client_override()
            .unwrap_or_else(|| size(px(theme::WINDOW_W), px(theme::WINDOW_H))),
    )
}

/// Min is a WINDOW viewport constraint, not a Div's intrinsic min-height.
/// A genuinely smaller desktop wins; the explicit canonical preference never
/// lowers the minimum when there is enough usable desktop space.
fn fit_for_request(visible: Size<Pixels>, requested: Size<Pixels>) -> WindowFit {
    let available = size(
        px(f32::from(visible.width - px(16.)).floor().max(1.)),
        px(f32::from(visible.height - px(72.)).floor().max(1.)),
    );
    let minimum = size(
        px(theme::WINDOW_MIN_W).min(available.width),
        px(theme::WINDOW_MIN_H).min(available.height),
    );
    let initial = size(
        requested.width.max(minimum.width).min(available.width),
        requested.height.max(minimum.height).min(available.height),
    );
    WindowFit {
        initial,
        minimum,
        available,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn canonical_viewport_has_the_required_effective_minimum() {
        let fit = fit_for_request(size(px(1280.), px(800.)), size(px(1024.), px(576.)));
        assert_eq!(fit.minimum, size(px(800.), px(576.)));
        assert_eq!(fit.initial, size(px(1024.), px(576.)));
        let small_request = fit_for_request(size(px(1280.), px(800.)), size(px(640.), px(400.)));
        assert_eq!(small_request.initial, fit.minimum);
        assert_eq!(small_request.minimum, fit.minimum);
    }
    #[test]
    fn genuinely_small_desktop_relaxes_and_logs_the_actual_minimum_without_overflow() {
        for scale in [1., 1.5, 2.] {
            let visible = size(px(1280. / scale), px(800. / scale));
            let fit = fit_for_request(visible, size(px(1280.), px(800.)));
            assert!(fit.initial.width + px(16.) <= visible.width);
            assert!(fit.initial.height + px(72.) <= visible.height);
            assert!(
                fit.minimum.width <= fit.initial.width && fit.minimum.height <= fit.initial.height
            );
            assert!(
                fit.initial.width <= fit.available.width
                    && fit.initial.height <= fit.available.height
            );
        }
        let fit = fit_for_request(size(px(640.), px(480.)), size(px(1024.), px(576.)));
        assert_eq!(fit.minimum, size(px(624.), px(408.)));
        assert_eq!(fit.initial, fit.minimum);
    }
}

/// Explicit comparison client size, not a global display/scale modification.
fn canonical_client_override() -> Option<Size<Pixels>> {
    let value = std::env::var("OMNIPANEL_NATIVE_CLIENT").ok()?;
    let (w, h) = value.split_once('x')?;
    let w: f32 = w.parse().ok()?;
    let h: f32 = h.parse().ok()?;
    if !w.is_finite() || !h.is_finite() || w < 640. || h < 400. || w > 2560. || h > 1600. {
        return None;
    }
    Some(size(px(w), px(h)))
}
