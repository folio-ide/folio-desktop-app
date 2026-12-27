//! Shared background task runner avoiding ad-hoc `std::thread::spawn` + `mpsc` boilerplate.

use gpui_kit::gpui::Context;

/// Executes blocking `work` on GPUI's background executor and delivers its result to `on_done`
/// on the foreground UI thread if the entity `V` is still alive.
pub(crate) fn spawn_blocking<T, V, W, F>(cx: &mut Context<V>, work: W, on_done: F)
where
    T: Send + 'static,
    V: 'static,
    W: FnOnce() -> T + Send + 'static,
    F: FnOnce(&mut V, T, &mut Context<V>) + 'static,
{
    cx.spawn(async move |this, cx| {
        let output = cx.background_executor().spawn(async move { work() }).await;
        let _ = this.update(cx, |entity, cx| {
            on_done(entity, output, cx);
            cx.notify();
        });
    })
    .detach();
}
