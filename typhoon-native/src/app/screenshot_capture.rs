//! App-owned, bounded handoff for egui's asynchronous screenshot callback.

use std::sync::{
    Arc,
    mpsc::{Receiver, TryRecvError, sync_channel},
};

use eframe::egui;

#[derive(Default)]
pub(crate) struct ScreenshotCapture {
    pending: Option<Receiver<Arc<egui::ColorImage>>>,
}

impl ScreenshotCapture {
    /// Arm one capture without replacing a request whose pixels have not been drained.
    pub(super) fn request(&mut self, ctx: &egui::Context) -> bool {
        if self.pending.is_some() {
            return false;
        }
        let (tx, rx) = sync_channel(1);
        let repaint = ctx.clone();
        let viewport = ctx.viewport_id();
        ctx.request_screenshot(move |image| {
            if tx.try_send(image).is_ok() {
                // egui does not request a new frame when screenshot pixels arrive.
                repaint.request_repaint_of(viewport);
            }
        });
        self.pending = Some(rx);
        true
    }

    /// Leave an unfinished capture armed; release completed or cancelled captures.
    pub(super) fn take(&mut self) -> Option<Arc<egui::ColorImage>> {
        let result = self.pending.as_ref()?.try_recv();
        match result {
            Ok(image) => {
                self.pending = None;
                Some(image)
            }
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                self.pending = None;
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn arm(capture: &mut ScreenshotCapture, ctx: &egui::Context) -> egui::ScreenshotCallback {
        let mut output = ctx.run_pass(egui::RawInput::default(), |ctx| {
            assert!(capture.request(ctx));
        });
        let callback = output
            .viewport_output
            .values()
            .flat_map(|viewport| &viewport.commands)
            .find_map(|command| match command {
                egui::ViewportCommand::Screenshot(callback) => Some(callback.clone()),
                _ => None,
            })
            .expect("request must issue a real viewport screenshot command");
        output.textures_delta.clear();
        callback
    }

    fn pixels() -> Arc<egui::ColorImage> {
        Arc::new(egui::ColorImage::from_rgba_unmultiplied(
            [2, 1],
            &[1, 2, 3, 255, 20, 30, 40, 255],
        ))
    }

    #[test]
    fn empty_capture_is_nonblocking() {
        let mut capture = ScreenshotCapture::default();
        assert!(capture.take().is_none());
    }

    #[test]
    fn pending_capture_is_not_replaced_and_delivers_exact_pixels_once() {
        let ctx = egui::Context::default();
        let mut capture = ScreenshotCapture::default();
        let callback = arm(&mut capture, &ctx);
        assert!(capture.take().is_none());
        assert!(
            !capture.request(&ctx),
            "must not discard an in-flight receiver"
        );
        let image = pixels();
        callback.complete(image.clone());
        let received = capture.take().expect("capture must deliver its pixels");
        assert!(Arc::ptr_eq(&received, &image));
        assert_eq!(received.resolution(), [2, 1]);
        assert_eq!(received.pixels()[1].to_array(), [20, 30, 40, 255]);
        assert!(capture.take().is_none());
        let next = arm(&mut capture, &ctx);
        next.complete(image.clone());
        assert!(Arc::ptr_eq(&capture.take().unwrap(), &image));
    }

    #[test]
    fn cancelled_callback_releases_capture_for_retry() {
        let ctx = egui::Context::default();
        let mut capture = ScreenshotCapture::default();
        drop(arm(&mut capture, &ctx));
        assert!(capture.take().is_none());
        let callback = arm(&mut capture, &ctx);
        callback.complete(pixels());
        assert!(capture.take().is_some());
    }

    #[test]
    fn delivery_wakes_an_idle_ui() {
        let ctx = egui::Context::default();
        let wakeups = Arc::new(AtomicUsize::new(0));
        let observed = wakeups.clone();
        ctx.set_request_repaint_callback(move |_| {
            observed.fetch_add(1, Ordering::Relaxed);
        });
        let mut capture = ScreenshotCapture::default();
        let callback = arm(&mut capture, &ctx);
        for _ in 0..3 {
            let mut output = ctx.run_pass(egui::RawInput::default(), |_| {});
            output.textures_delta.clear();
        }
        wakeups.store(0, Ordering::Relaxed);
        callback.complete(pixels());
        assert!(wakeups.load(Ordering::Relaxed) > 0);
        assert!(capture.take().is_some());
    }

    #[test]
    fn independent_apps_do_not_share_captured_pixels() {
        let ctx = egui::Context::default();
        let mut first = ScreenshotCapture::default();
        let mut second = ScreenshotCapture::default();
        let first_callback = arm(&mut first, &ctx);
        let second_callback = arm(&mut second, &ctx);
        second_callback.complete(pixels());
        assert!(first.take().is_none());
        assert!(second.take().is_some());
        first_callback.complete(pixels());
        assert!(first.take().is_some());
    }

    #[test]
    fn callback_after_app_drop_is_harmless() {
        let ctx = egui::Context::default();
        let mut capture = ScreenshotCapture::default();
        let callback = arm(&mut capture, &ctx);
        drop(capture);
        callback.complete(pixels());
    }
}
