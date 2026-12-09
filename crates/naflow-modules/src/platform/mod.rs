//! Backends natifs, un par plateforme.

use std::sync::Arc;

use crate::Backend;

#[cfg(target_os = "android")]
mod android;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod desktop;
#[cfg(target_os = "ios")]
mod ios;

/// Le backend de la plateforme pour laquelle le programme est compilé.
pub(crate) fn native_backend() -> Arc<dyn Backend> {
    #[cfg(target_os = "android")]
    return Arc::new(android::AndroidBackend);
    #[cfg(target_os = "ios")]
    return Arc::new(ios::IosBackend);
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    return Arc::new(desktop::DesktopBackend);
}
