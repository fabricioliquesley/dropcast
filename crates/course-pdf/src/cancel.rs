//! Sinal de cancelamento compartilhado entre a UI e o pipeline.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Pedido de cancelamento. Os clones compartilham o mesmo sinal.
///
/// ```
/// let token = course_pdf::CancelToken::default();
/// token.clone().cancel();
/// assert!(token.is_cancelled());
/// ```
#[derive(Debug, Clone, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}
