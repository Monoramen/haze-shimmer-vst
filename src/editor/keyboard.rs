//! Keyboard focus of the native window.
//!
//! On Windows a plugin window embedded in a host is not focused by a click, so the host would keep
//! receiving the keys. Typing takes the focus and gives it back, so transport shortcuts work again.

#[cfg(windows)]
mod native {
    #[repr(C)]
    #[derive(Default)]
    struct Point {
        x: i32,
        y: i32,
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetCursorPos(point: *mut Point) -> i32;
        fn WindowFromPoint(point: Point) -> isize;
        fn GetFocus() -> isize;
        fn SetFocus(window: isize) -> isize;
    }

    /// Window handles; 0 means none.
    #[derive(Clone, Copy, Default)]
    pub struct Focus {
        own: isize,
        previous: isize,
    }

    impl Focus {
        /// Focuses the window under the cursor. Call this in response to a click.
        pub fn take() -> Self {
            // SAFETY: plain Win32 calls on the GUI thread; invalid handles are rejected by the OS.
            unsafe {
                let mut point = Point::default();
                if GetCursorPos(&mut point) == 0 {
                    return Self::default();
                }
                let own = WindowFromPoint(point);
                let previous = GetFocus();
                if own == 0 || own == previous {
                    return Self::default();
                }
                SetFocus(own);
                Self { own, previous }
            }
        }

        /// Returns the focus, unless it has already moved somewhere else.
        pub fn release(self) {
            // SAFETY: as above.
            unsafe {
                if self.own != 0 && self.previous != 0 && GetFocus() == self.own {
                    SetFocus(self.previous);
                }
            }
        }
    }
}

#[cfg(not(windows))]
mod native {
    #[derive(Clone, Copy, Default)]
    pub struct Focus;

    impl Focus {
        pub fn take() -> Self {
            Self
        }

        pub fn release(self) {}
    }
}

pub use native::Focus;
