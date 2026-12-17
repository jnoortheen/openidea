pub mod glyph_atlas;
pub mod renderer;

use crate::draw::UiEvent;
use crate::lua_ui::LuaUi;
use crate::macos::renderer::MetalRenderer;
use crate::rpc::ServerClient;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSEvent, NSEventModifierFlags, NSMenu,
    NSMenuItem, NSPasteboard, NSPasteboardTypeString, NSView, NSWindow, NSWindowStyleMask,
};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSObjectProtocol, NSString};
use objc2_metal::MTLPixelFormat;
use objc2_quartz_core::CAMetalLayer;
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Stores a pointer to the active `MetalView` so background threads (Luau file watcher,
/// `openidea-server` notification handler) can wake the main AppKit thread on demand.
static ACTIVE_VIEW_PTR: AtomicUsize = AtomicUsize::new(0);

pub fn clipboard_get() -> Option<String> {
    let pb = NSPasteboard::generalPasteboard();
    unsafe { pb.stringForType(NSPasteboardTypeString) }.map(|s| s.to_string())
}

pub fn clipboard_set(text: &str) {
    let pb = NSPasteboard::generalPasteboard();
    pb.clearContents();
    let ns = NSString::from_str(text);
    unsafe {
        let _ = pb.setString_forType(&ns, NSPasteboardTypeString);
    }
}

pub fn wake_main_view() {
    let ptr = ACTIVE_VIEW_PTR.load(Ordering::Acquire);
    if ptr == 0 {
        return;
    }
    unsafe {
        let obj = ptr as *const AnyObject;
        let _: () = msg_send![
            obj,
            performSelectorOnMainThread: sel!(handleExternalWake),
            withObject: std::ptr::null::<AnyObject>(),
            waitUntilDone: false
        ];
    }
}

struct MetalViewIvars {
    state: RefCell<Option<ViewState>>,
}

struct ViewState {
    layer: Retained<CAMetalLayer>,
    renderer: MetalRenderer,
    ui: LuaUi,
}

define_class!(
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = MetalViewIvars]
    struct MetalView;

    unsafe impl NSObjectProtocol for MetalView {}

    impl MetalView {
        #[unsafe(method(acceptsFirstResponder))]
        fn accepts_first_responder(&self) -> bool {
            true
        }

        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(setFrameSize:))]
        fn set_frame_size(&self, new_size: CGSize) {
            let _: () = unsafe { msg_send![super(self), setFrameSize: new_size] };
            let scale = self.window().map(|w| w.backingScaleFactor() as f32).unwrap_or(2.0);
            self.dispatch_event(UiEvent::Resize {
                width: new_size.width as f32,
                height: new_size.height as f32,
                scale,
            });
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            let loc = self.convertPoint_fromView(event.locationInWindow(), None);
            let flags = event.modifierFlags();
            self.dispatch_event(UiEvent::MouseDown {
                x: loc.x as f32,
                y: loc.y as f32,
                button: 0,
                cmd: flags.contains(NSEventModifierFlags::Command),
                shift: flags.contains(NSEventModifierFlags::Shift),
            });
        }

        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, event: &NSEvent) {
            let loc = self.convertPoint_fromView(event.locationInWindow(), None);
            self.dispatch_event(UiEvent::MouseDrag {
                x: loc.x as f32,
                y: loc.y as f32,
            });
        }

        #[unsafe(method(scrollWheel:))]
        fn scroll_wheel(&self, event: &NSEvent) {
            let loc = self.convertPoint_fromView(event.locationInWindow(), None);
            let dx = event.scrollingDeltaX() as f32;
            let dy = event.scrollingDeltaY() as f32;
            self.dispatch_event(UiEvent::Scroll {
                x: loc.x as f32,
                y: loc.y as f32,
                dx,
                dy,
            });
        }

        #[unsafe(method(keyDown:))]
        fn key_down(&self, event: &NSEvent) {
            let flags = event.modifierFlags();
            let key = event
                .charactersIgnoringModifiers()
                .map(|s| s.to_string())
                .unwrap_or_default();
            let text = event
                .characters()
                .map(|s| s.to_string())
                .unwrap_or_default();
            let cmd = flags.contains(NSEventModifierFlags::Command);
            // Cmd+R triggers a manual Luau reload.
            if cmd && key.eq_ignore_ascii_case("r") {
                if let Some(st) = self.ivars().state.borrow_mut().as_mut() {
                    st.ui.reload();
                }
                self.redraw_now();
                return;
            }
            self.dispatch_event(UiEvent::KeyDown {
                key,
                text,
                key_code: event.keyCode(),
                cmd,
                ctrl: flags.contains(NSEventModifierFlags::Control),
                alt: flags.contains(NSEventModifierFlags::Option),
                shift: flags.contains(NSEventModifierFlags::Shift),
            });
        }

        #[unsafe(method(handleExternalWake))]
        fn handle_external_wake(&self) {
            self.redraw_now();
        }
    }
);

impl MetalView {
    fn new(mtm: MainThreadMarker, frame: CGRect, renderer: MetalRenderer, ui: LuaUi) -> Retained<Self> {
        let layer = CAMetalLayer::new();
        layer.setDevice(Some(renderer.device()));
        layer.setPixelFormat(MTLPixelFormat::BGRA8Unorm);

        let this = mtm
            .alloc::<Self>()
            .set_ivars(MetalViewIvars { state: RefCell::new(Some(ViewState { layer: layer.clone(), renderer, ui })) });
        let view: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: frame] };
        view.setWantsLayer(true);
        view.setLayer(Some(&layer));
        view
    }

    fn dispatch_event(&self, event: UiEvent) {
        if let Some(st) = self.ivars().state.borrow_mut().as_mut() {
            st.ui.on_event(&event);
        }
        self.redraw_now();
    }

    fn redraw_now(&self) {
        let bounds = self.bounds();
        let scale = self.window().map(|w| w.backingScaleFactor() as f32).unwrap_or(2.0);
        let width_pt = bounds.size.width.max(1.0) as f32;
        let height_pt = bounds.size.height.max(1.0) as f32;

        if let Some(st) = self.ivars().state.borrow_mut().as_mut() {
            st.layer.setContentsScale(scale as f64);
            st.layer.setDrawableSize(CGSize { width: (width_pt * scale) as f64, height: (height_pt * scale) as f64 });
            let draw_list = st.ui.render(width_pt, height_pt);
            st.renderer.render(&st.layer, &draw_list, width_pt, height_pt, scale);
        }
    }
}

pub fn run_app(
    script_path: PathBuf,
    project_root: PathBuf,
    runtime: tokio::runtime::Handle,
    server: Option<Arc<ServerClient>>,
) -> Result<(), Box<dyn std::error::Error>> {
    let mtm = MainThreadMarker::new().expect("run_app must be called on the main thread");
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Regular);

    install_menu_bar(&app, mtm);

    let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(wake_main_view);
    if let Some(srv) = &server {
        srv.set_wake_callback(wake.clone());
    }

    let renderer = MetalRenderer::new();
    let ui = LuaUi::new(script_path, project_root, runtime, server, wake)?;

    let frame = CGRect { origin: CGPoint { x: 0.0, y: 0.0 }, size: CGSize { width: 1180.0, height: 760.0 } };
    let style = NSWindowStyleMask::Titled
        | NSWindowStyleMask::Closable
        | NSWindowStyleMask::Miniaturizable
        | NSWindowStyleMask::Resizable;

    let window = unsafe {
        NSWindow::initWithContentRect_styleMask_backing_defer(
            mtm.alloc(),
            frame,
            style,
            NSBackingStoreType::Buffered,
            false,
        )
    };
    window.setTitle(&NSString::from_str("OpenIDEA Metal + Luau Prototype"));
    window.center();

    let view = MetalView::new(mtm, frame, renderer, ui);
    ACTIVE_VIEW_PTR.store(Retained::as_ptr(&view) as usize, Ordering::Release);

    window.setContentView(Some(&view));
    window.makeFirstResponder(Some(&view));
    window.makeKeyAndOrderFront(None);

    #[allow(deprecated)]
    app.activateIgnoringOtherApps(true);

    // Initial event-driven frame; after this, CPU drops to 0% until an event or hot-reload occurs.
    view.redraw_now();
    app.run();

    ACTIVE_VIEW_PTR.store(0, Ordering::Release);
    Ok(())
}

fn install_menu_bar(app: &NSApplication, mtm: MainThreadMarker) {
    let menubar = NSMenu::new(mtm);
    let app_menu_item = NSMenuItem::new(mtm);
    menubar.addItem(&app_menu_item);

    let app_menu = NSMenu::new(mtm);
    let quit_title = NSString::from_str("Quit OpenIDEA Metal");
    let quit_key = NSString::from_str("q");
    let quit_item = unsafe {
        NSMenuItem::initWithTitle_action_keyEquivalent(mtm.alloc(), &quit_title, Some(sel!(terminate:)), &quit_key)
    };
    app_menu.addItem(&quit_item);
    app_menu_item.setSubmenu(Some(&app_menu));
    app.setMainMenu(Some(&menubar));
}
