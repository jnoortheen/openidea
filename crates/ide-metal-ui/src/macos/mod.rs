pub mod glyph_atlas;
pub mod icon_atlas;
pub mod image_cache;
pub mod renderer;

use crate::draw::{CursorKind, MenuItemSpec, UiEvent, WindowSpec};
use crate::lua_ui::LuaUi;
use crate::macos::renderer::MetalRenderer;
use crate::platform::PlatformState;
use crate::rpc::ServerClient;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject, Sel};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSCursor, NSDragOperation, NSDraggingDestination,
    NSDraggingInfo, NSEvent, NSEventModifierFlags, NSMenu, NSMenuItem, NSModalResponseOK, NSOpenPanel, NSPasteboard,
    NSPasteboardTypeFileURL, NSPasteboardTypeString, NSSavePanel, NSTextInputClient, NSTrackingArea,
    NSTrackingAreaOptions, NSView, NSWindow, NSWindowDelegate, NSWindowStyleMask, NSWindowTitleVisibility,
};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{
    NSArray, NSAttributedString, NSNotFound, NSNotification, NSObject, NSObjectProtocol, NSPoint, NSRange, NSRect,
    NSString, NSURL,
};
use objc2_metal::MTLPixelFormat;
use objc2_quartz_core::CAMetalLayer;
use parking_lot::Mutex;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Stores a pointer to the primary `MetalView` so background threads (Luau file watcher,
/// `openidea-server` notification handler, frame timers) and host callbacks can wake it.
static ACTIVE_VIEW_PTR: AtomicUsize = AtomicUsize::new(0);

#[derive(Clone)]
struct AppLaunchCtx {
    script_path: PathBuf,
    project_root: PathBuf,
    runtime: tokio::runtime::Handle,
    server: Option<Arc<ServerClient>>,
    platform: Arc<Mutex<PlatformState>>,
}

struct SecondaryWindowDelegateIvars {
    window_id: String,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = SecondaryWindowDelegateIvars]
    struct SecondaryWindowDelegate;

    unsafe impl NSObjectProtocol for SecondaryWindowDelegate {}

    unsafe impl NSWindowDelegate for SecondaryWindowDelegate {
        #[unsafe(method(windowWillClose:))]
        fn window_will_close(&self, _notification: &NSNotification) {
            let id = self.ivars().window_id.clone();
            let removed = SECONDARY_WINDOWS.with(|map| map.borrow_mut().remove(&id).is_some());
            if removed {
                let ptr = ACTIVE_VIEW_PTR.load(Ordering::Acquire);
                if ptr != 0 {
                    unsafe {
                        let view = &*(ptr as *const MetalView);
                        view.dispatch_event(UiEvent::WindowClosed { id });
                    }
                }
            }
        }
    }
);

impl SecondaryWindowDelegate {
    fn new(mtm: MainThreadMarker, window_id: String) -> Retained<Self> {
        let this = mtm.alloc::<Self>().set_ivars(SecondaryWindowDelegateIvars { window_id });
        unsafe { msg_send![super(this), init] }
    }
}

type SecondaryWindowEntry = (Retained<NSWindow>, Retained<MetalView>, Retained<SecondaryWindowDelegate>);

thread_local! {
    static APP_CTX: RefCell<Option<AppLaunchCtx>> = const { RefCell::new(None) };
    static SECONDARY_WINDOWS: RefCell<HashMap<String, SecondaryWindowEntry>> =
        RefCell::new(HashMap::new());
}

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

pub fn set_cursor(kind: CursorKind) {
    if ACTIVE_VIEW_PTR.load(Ordering::Acquire) == 0 {
        return;
    }
    #[allow(deprecated)]
    let cursor = match kind {
        CursorKind::Arrow => NSCursor::arrowCursor(),
        CursorKind::IBeam => NSCursor::IBeamCursor(),
        CursorKind::Pointer => NSCursor::pointingHandCursor(),
        CursorKind::ResizeEw => NSCursor::resizeLeftRightCursor(),
        CursorKind::ResizeNs => NSCursor::resizeUpDownCursor(),
    };
    cursor.set();
}

pub fn set_window_title(title: &str) {
    let ptr = ACTIVE_VIEW_PTR.load(Ordering::Acquire);
    if ptr == 0 {
        return;
    }
    unsafe {
        let view = &*(ptr as *const MetalView);
        if let Some(window) = view.window() {
            window.setTitle(&NSString::from_str(title));
        }
    }
}

pub fn set_accessibility_label(label: &str) {
    let ptr = ACTIVE_VIEW_PTR.load(Ordering::Acquire);
    if ptr == 0 {
        return;
    }
    unsafe {
        let obj = ptr as *const AnyObject;
        let ns = NSString::from_str(label);
        let _: () = msg_send![obj, setAccessibilityLabel: &*ns];
    }
}

pub fn set_menu_bar(menus: &[MenuItemSpec]) {
    let ptr = ACTIVE_VIEW_PTR.load(Ordering::Acquire);
    if ptr == 0 {
        return;
    }
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let app = NSApplication::sharedApplication(mtm);
    let target: Option<&AnyObject> = Some(unsafe { &*(ptr as *const AnyObject) });

    let menubar = NSMenu::new(mtm);
    add_app_menu(&menubar, mtm);

    for top in menus {
        let top_item = NSMenuItem::new(mtm);
        let submenu = build_submenu(mtm, &top.title, &top.submenu, target);
        top_item.setSubmenu(Some(&submenu));
        menubar.addItem(&top_item);
    }

    app.setMainMenu(Some(&menubar));
}

fn build_submenu(
    mtm: MainThreadMarker,
    title: &str,
    items: &[MenuItemSpec],
    target: Option<&AnyObject>,
) -> Retained<NSMenu> {
    let menu = NSMenu::initWithTitle(mtm.alloc(), &NSString::from_str(title));
    menu.setAutoenablesItems(false);
    for spec in items {
        if spec.separator {
            menu.addItem(&NSMenuItem::separatorItem(mtm));
            continue;
        }
        let item_title = NSString::from_str(&spec.title);
        let key = NSString::from_str(&spec.key);
        let action = if spec.submenu.is_empty() { Some(sel!(handleMenuAction:)) } else { None };
        let item = unsafe { NSMenuItem::initWithTitle_action_keyEquivalent(mtm.alloc(), &item_title, action, &key) };

        let mut mask = NSEventModifierFlags::empty();
        if spec.cmd {
            mask |= NSEventModifierFlags::Command;
        }
        if spec.shift {
            mask |= NSEventModifierFlags::Shift;
        }
        if spec.alt {
            mask |= NSEventModifierFlags::Option;
        }
        if spec.ctrl {
            mask |= NSEventModifierFlags::Control;
        }
        if !spec.key.is_empty() {
            item.setKeyEquivalentModifierMask(mask);
        }
        item.setEnabled(spec.enabled);

        if !spec.submenu.is_empty() {
            let sub = build_submenu(mtm, &spec.title, &spec.submenu, target);
            item.setSubmenu(Some(&sub));
        } else {
            let id_ns = NSString::from_str(&spec.id);
            unsafe {
                item.setTarget(target);
                item.setRepresentedObject(Some(&*id_ns));
            }
        }
        menu.addItem(&item);
    }
    menu
}

pub fn open_window(spec: WindowSpec) -> bool {
    let Some(mtm) = MainThreadMarker::new() else {
        return false;
    };

    // If window already exists, update title and bring to front.
    let existing = SECONDARY_WINDOWS.with(|map| {
        map.borrow().get(&spec.id).map(|(w, _, _)| {
            w.setTitle(&NSString::from_str(&spec.title));
            w.makeKeyAndOrderFront(None);
        })
    });
    if existing.is_some() {
        return true;
    }

    let Some(ctx) = APP_CTX.with(|c| c.borrow().clone()) else {
        return false;
    };

    let script = match &spec.entry {
        Some(rel) => ctx.script_path.parent().unwrap_or_else(|| std::path::Path::new(".")).join(rel),
        None => ctx.script_path.clone(),
    };

    let win_id = spec.id.clone();
    let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(wake_main_view);
    let Ok(ui) = LuaUi::new_for_window(
        script,
        ctx.project_root,
        ctx.runtime,
        ctx.server,
        wake,
        Some(win_id),
        Some(ctx.platform),
    ) else {
        return false;
    };
    let renderer = MetalRenderer::new();

    let frame = CGRect {
        origin: CGPoint { x: 0.0, y: 0.0 },
        size: CGSize { width: spec.width.max(320.0) as f64, height: spec.height.max(200.0) as f64 },
    };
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
    window.setTitle(&NSString::from_str(&spec.title));
    window.setAcceptsMouseMovedEvents(true);
    window.center();

    let delegate = SecondaryWindowDelegate::new(mtm, spec.id.clone());
    window.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));

    let view = MetalView::new(mtm, frame, renderer, ui);
    window.setContentView(Some(&view));
    window.makeFirstResponder(Some(&view));
    window.makeKeyAndOrderFront(None);
    view.redraw_now();

    SECONDARY_WINDOWS.with(|map| {
        map.borrow_mut().insert(spec.id, (window, view, delegate));
    });
    true
}

pub fn close_window(id: &str) -> bool {
    let removed = SECONDARY_WINDOWS.with(|map| map.borrow_mut().remove(id));
    if let Some((window, _, _)) = removed {
        window.close();
        let ptr = ACTIVE_VIEW_PTR.load(Ordering::Acquire);
        if ptr != 0 {
            unsafe {
                let view = &*(ptr as *const MetalView);
                view.dispatch_event(UiEvent::WindowClosed { id: id.to_owned() });
            }
        }
        true
    } else {
        false
    }
}

pub fn focus_window(id: &str) -> bool {
    SECONDARY_WINDOWS.with(|map| {
        if let Some((window, _, _)) = map.borrow().get(id) {
            window.makeKeyAndOrderFront(None);
            true
        } else {
            false
        }
    })
}

pub fn open_file_dialog(
    title: Option<&str>,
    directory: Option<&str>,
    multiple: bool,
    directories: bool,
) -> Vec<String> {
    let Some(mtm) = MainThreadMarker::new() else {
        return Vec::new();
    };
    let panel = NSOpenPanel::openPanel(mtm);
    panel.setCanChooseFiles(!directories);
    panel.setCanChooseDirectories(directories);
    panel.setAllowsMultipleSelection(multiple);
    if let Some(t) = title {
        panel.setTitle(Some(&NSString::from_str(t)));
    }
    if let Some(dir) = directory {
        let url = NSURL::fileURLWithPath(&NSString::from_str(dir));
        panel.setDirectoryURL(Some(&url));
    }
    if panel.runModal() != NSModalResponseOK {
        return Vec::new();
    }
    let urls = panel.URLs();
    let mut out = Vec::with_capacity(urls.len());
    for i in 0..urls.len() {
        let url = urls.objectAtIndex(i);
        if let Some(path) = url.path() {
            out.push(path.to_string());
        }
    }
    out
}

pub fn save_file_dialog(title: Option<&str>, directory: Option<&str>, default_name: Option<&str>) -> Option<String> {
    let mtm = MainThreadMarker::new()?;
    let panel = NSSavePanel::savePanel(mtm);
    if let Some(t) = title {
        panel.setTitle(Some(&NSString::from_str(t)));
    }
    if let Some(dir) = directory {
        let url = NSURL::fileURLWithPath(&NSString::from_str(dir));
        panel.setDirectoryURL(Some(&url));
    }
    if let Some(name) = default_name {
        panel.setNameFieldStringValue(&NSString::from_str(name));
    }
    if panel.runModal() != NSModalResponseOK {
        return None;
    }
    panel.URL().and_then(|u| u.path()).map(|p| p.to_string())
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

#[derive(Default)]
struct ImeState {
    marked_text: String,
    marked_selected_range: NSRange,
    committed_during_key: Option<String>,
    marked_during_key: bool,
    command_during_key: bool,
}

struct MetalViewIvars {
    state: RefCell<Option<ViewState>>,
    ime: RefCell<ImeState>,
}

struct ViewState {
    layer: Retained<CAMetalLayer>,
    renderer: MetalRenderer,
    ui: LuaUi,
}

fn extract_nsstring(obj: &AnyObject) -> String {
    if let Some(attr) = obj.downcast_ref::<NSAttributedString>() {
        attr.string().to_string()
    } else if let Some(s) = obj.downcast_ref::<NSString>() {
        s.to_string()
    } else {
        String::new()
    }
}

define_class!(
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = MetalViewIvars]
    struct MetalView;

    unsafe impl NSObjectProtocol for MetalView {}

    unsafe impl NSDraggingDestination for MetalView {
        #[unsafe(method(draggingEntered:))]
        fn dragging_entered(&self, _sender: &ProtocolObject<dyn NSDraggingInfo>) -> NSDragOperation {
            NSDragOperation::Copy
        }

        #[unsafe(method(performDragOperation:))]
        fn perform_drag_operation(&self, sender: &ProtocolObject<dyn NSDraggingInfo>) -> bool {
            let pb = sender.draggingPasteboard();
            let mut paths = Vec::new();
            if let Some(items) = pb.pasteboardItems() {
                for i in 0..items.len() {
                    let item = items.objectAtIndex(i);
                    if let Some(url_str) = unsafe { item.stringForType(NSPasteboardTypeFileURL) }
                        && let Some(url) = NSURL::URLWithString(&url_str)
                        && let Some(path) = url.path()
                    {
                        paths.push(path.to_string());
                    }
                }
            }
            if paths.is_empty() {
                false
            } else {
                let loc = self.convertPoint_fromView(sender.draggingLocation(), None);
                self.dispatch_event(UiEvent::FilesDropped { paths, x: loc.x as f32, y: loc.y as f32 });
                true
            }
        }
    }

    unsafe impl NSTextInputClient for MetalView {
        #[unsafe(method(insertText:replacementRange:))]
        fn insert_text_replacement_range(&self, string: &AnyObject, _replacement_range: NSRange) {
            let text = extract_nsstring(string);
            {
                let mut ime = self.ivars().ime.borrow_mut();
                ime.marked_text.clear();
                ime.marked_selected_range = NSRange::new(0, 0);
                ime.committed_during_key = Some(text.clone());
            }
            if !text.is_empty() {
                self.dispatch_event(UiEvent::TextInput { text });
            }
        }

        #[unsafe(method(doCommandBySelector:))]
        fn do_command_by_selector(&self, _selector: Sel) {
            self.ivars().ime.borrow_mut().command_during_key = true;
        }

        #[unsafe(method(setMarkedText:selectedRange:replacementRange:))]
        fn set_marked_text_selected_range_replacement_range(
            &self,
            string: &AnyObject,
            selected_range: NSRange,
            _replacement_range: NSRange,
        ) {
            let text = extract_nsstring(string);
            let cursor = selected_range.location;
            {
                let mut ime = self.ivars().ime.borrow_mut();
                ime.marked_text = text.clone();
                ime.marked_selected_range = selected_range;
                ime.marked_during_key = true;
            }
            self.dispatch_event(UiEvent::ImePreedit { text, cursor });
        }

        #[unsafe(method(unmarkText))]
        fn unmark_text(&self) {
            let had = {
                let mut ime = self.ivars().ime.borrow_mut();
                let had = !ime.marked_text.is_empty();
                ime.marked_text.clear();
                ime.marked_selected_range = NSRange::new(0, 0);
                had
            };
            if had {
                self.dispatch_event(UiEvent::ImePreedit { text: String::new(), cursor: 0 });
            }
        }

        #[unsafe(method(selectedRange))]
        fn selected_range(&self) -> NSRange {
            NSRange::new(0, 0)
        }

        #[unsafe(method(markedRange))]
        fn marked_range(&self) -> NSRange {
            let ime = self.ivars().ime.borrow();
            if ime.marked_text.is_empty() {
                NSRange::new(NSNotFound as usize, 0)
            } else {
                NSRange::new(0, ime.marked_text.encode_utf16().count())
            }
        }

        #[unsafe(method(hasMarkedText))]
        fn has_marked_text(&self) -> bool {
            !self.ivars().ime.borrow().marked_text.is_empty()
        }

        #[unsafe(method_id(attributedSubstringForProposedRange:actualRange:))]
        fn attributed_substring_for_proposed_range(
            &self,
            _range: NSRange,
            _actual_range: *mut NSRange,
        ) -> Option<Retained<NSAttributedString>> {
            None
        }

        #[unsafe(method_id(validAttributesForMarkedText))]
        fn valid_attributes_for_marked_text(&self) -> Retained<NSArray<NSString>> {
            NSArray::new()
        }

        #[unsafe(method(firstRectForCharacterRange:actualRange:))]
        fn first_rect_for_character_range(&self, _range: NSRange, _actual_range: *mut NSRange) -> NSRect {
            let Some(window) = self.window() else {
                return NSRect::ZERO;
            };
            let frame = window.frame();
            NSRect::new(
                NSPoint::new(frame.origin.x + 120.0, frame.origin.y + frame.size.height - 120.0),
                CGSize::new(1.0, 18.0),
            )
        }

        #[unsafe(method(characterIndexForPoint:))]
        fn character_index_for_point(&self, _point: NSPoint) -> usize {
            0
        }
    }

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
            let width = self.bounds().size.width;
            // Empty center area of the unified 40px Islands titlebar drags the window natively.
            if loc.y <= 40.0
                && loc.x > 280.0
                && loc.x < width - 190.0
                && let Some(win) = self.window()
            {
                win.performWindowDragWithEvent(event);
                return;
            }
            self.dispatch_mouse_down(event, 0);
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, event: &NSEvent) {
            self.dispatch_mouse_up(event, 0);
        }

        #[unsafe(method(rightMouseDown:))]
        fn right_mouse_down(&self, event: &NSEvent) {
            self.dispatch_mouse_down(event, 1);
        }

        #[unsafe(method(rightMouseUp:))]
        fn right_mouse_up(&self, event: &NSEvent) {
            self.dispatch_mouse_up(event, 1);
        }

        #[unsafe(method(otherMouseDown:))]
        fn other_mouse_down(&self, event: &NSEvent) {
            self.dispatch_mouse_down(event, 2);
        }

        #[unsafe(method(otherMouseUp:))]
        fn other_mouse_up(&self, event: &NSEvent) {
            self.dispatch_mouse_up(event, 2);
        }

        #[unsafe(method(mouseMoved:))]
        fn mouse_moved(&self, event: &NSEvent) {
            let loc = self.convertPoint_fromView(event.locationInWindow(), None);
            self.dispatch_event(UiEvent::MouseMove {
                x: loc.x as f32,
                y: loc.y as f32,
            });
        }

        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, event: &NSEvent) {
            let loc = self.convertPoint_fromView(event.locationInWindow(), None);
            self.dispatch_event(UiEvent::MouseDrag {
                x: loc.x as f32,
                y: loc.y as f32,
                button: 0,
            });
        }

        #[unsafe(method(rightMouseDragged:))]
        fn right_mouse_dragged(&self, event: &NSEvent) {
            let loc = self.convertPoint_fromView(event.locationInWindow(), None);
            self.dispatch_event(UiEvent::MouseDrag {
                x: loc.x as f32,
                y: loc.y as f32,
                button: 1,
            });
        }

        #[unsafe(method(scrollWheel:))]
        fn scroll_wheel(&self, event: &NSEvent) {
            let loc = self.convertPoint_fromView(event.locationInWindow(), None);
            let flags = event.modifierFlags();
            let dx = event.scrollingDeltaX() as f32;
            let dy = event.scrollingDeltaY() as f32;
            self.dispatch_event(UiEvent::Scroll {
                x: loc.x as f32,
                y: loc.y as f32,
                dx,
                dy,
                cmd: flags.contains(NSEventModifierFlags::Command),
                shift: flags.contains(NSEventModifierFlags::Shift),
            });
        }

        #[unsafe(method(keyDown:))]
        fn key_down(&self, event: &NSEvent) {
            let flags = event.modifierFlags();
            let key = event
                .charactersIgnoringModifiers()
                .map(|s| s.to_string())
                .unwrap_or_default();
            let raw_text = event
                .characters()
                .map(|s| s.to_string())
                .unwrap_or_default();
            let key_code = event.keyCode();
            let cmd = flags.contains(NSEventModifierFlags::Command);
            let ctrl = flags.contains(NSEventModifierFlags::Control);
            let alt = flags.contains(NSEventModifierFlags::Option);
            let shift = flags.contains(NSEventModifierFlags::Shift);

            // Cmd+R triggers a manual Luau reload.
            if cmd && key.eq_ignore_ascii_case("r") {
                if let Some(st) = self.ivars().state.borrow_mut().as_mut() {
                    st.ui.reload();
                }
                self.redraw_now();
                return;
            }

            // Shortcuts bypass IME so Cmd/Ctrl combos always reach keymap dispatch directly.
            if cmd || ctrl {
                self.dispatch_event(UiEvent::KeyDown { key, text: raw_text, key_code, cmd, ctrl, alt, shift });
                return;
            }

            // Run AppKit's input manager so dead keys (Option+e) and CJK IME work natively.
            {
                let mut ime = self.ivars().ime.borrow_mut();
                ime.committed_during_key = None;
                ime.marked_during_key = false;
                ime.command_during_key = false;
            }
            let events = NSArray::from_slice(&[event]);
            self.interpretKeyEvents(&events);

            let (committed, marked, command) = {
                let mut ime = self.ivars().ime.borrow_mut();
                (ime.committed_during_key.take(), ime.marked_during_key, ime.command_during_key)
            };

            // If IME is actively composing preedit text, don't emit a raw KeyDown.
            if marked {
                return;
            }

            let final_text = committed.unwrap_or_else(|| if command { String::new() } else { raw_text });
            self.dispatch_event(UiEvent::KeyDown {
                key,
                text: final_text,
                key_code,
                cmd,
                ctrl,
                alt,
                shift,
            });
        }

        #[unsafe(method(handleMenuAction:))]
        fn handle_menu_action(&self, sender: &NSMenuItem) {
            if let Some(obj) = sender.representedObject()
                && let Some(id) = obj.downcast_ref::<NSString>()
            {
                self.dispatch_event(UiEvent::MenuAction { id: id.to_string() });
            }
        }

        #[unsafe(method(handleExternalWake))]
        fn handle_external_wake(&self) {
            self.redraw_now();
            SECONDARY_WINDOWS.with(|map| {
                for (_, view, _) in map.borrow().values() {
                    view.redraw_now();
                }
            });
        }
    }
);

impl MetalView {
    fn new(mtm: MainThreadMarker, frame: CGRect, renderer: MetalRenderer, ui: LuaUi) -> Retained<Self> {
        let layer = CAMetalLayer::new();
        layer.setDevice(Some(renderer.device()));
        layer.setPixelFormat(MTLPixelFormat::BGRA8Unorm);

        let this = mtm.alloc::<Self>().set_ivars(MetalViewIvars {
            state: RefCell::new(Some(ViewState { layer: layer.clone(), renderer, ui })),
            ime: RefCell::new(ImeState::default()),
        });
        let view: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: frame] };
        view.setWantsLayer(true);
        view.setLayer(Some(&layer));

        // Register for file drag-and-drop onto the window.
        let drag_types = NSArray::from_slice(&[unsafe { NSPasteboardTypeFileURL }]);
        view.registerForDraggedTypes(&drag_types);

        // Install a tracking area so mouseMoved: fires for hover and cursor feedback.
        let options = NSTrackingAreaOptions::MouseMoved
            | NSTrackingAreaOptions::ActiveInKeyWindow
            | NSTrackingAreaOptions::InVisibleRect;
        let tracking_area = unsafe {
            NSTrackingArea::initWithRect_options_owner_userInfo(mtm.alloc(), CGRect::ZERO, options, Some(&view), None)
        };
        view.addTrackingArea(&tracking_area);

        view
    }

    fn dispatch_mouse_down(&self, event: &NSEvent, button: u32) {
        let loc = self.convertPoint_fromView(event.locationInWindow(), None);
        let flags = event.modifierFlags();
        self.dispatch_event(UiEvent::MouseDown {
            x: loc.x as f32,
            y: loc.y as f32,
            button,
            click_count: event.clickCount().max(1) as u32,
            cmd: flags.contains(NSEventModifierFlags::Command),
            ctrl: flags.contains(NSEventModifierFlags::Control),
            alt: flags.contains(NSEventModifierFlags::Option),
            shift: flags.contains(NSEventModifierFlags::Shift),
        });
    }

    fn dispatch_mouse_up(&self, event: &NSEvent, button: u32) {
        let loc = self.convertPoint_fromView(event.locationInWindow(), None);
        let flags = event.modifierFlags();
        self.dispatch_event(UiEvent::MouseUp {
            x: loc.x as f32,
            y: loc.y as f32,
            button,
            cmd: flags.contains(NSEventModifierFlags::Command),
            ctrl: flags.contains(NSEventModifierFlags::Control),
            alt: flags.contains(NSEventModifierFlags::Option),
            shift: flags.contains(NSEventModifierFlags::Shift),
        });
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

pub fn render_screenshot(
    draw_list: &crate::draw::DrawList,
    width_pt: f32,
    height_pt: f32,
    scale: f32,
    out_path: &std::path::Path,
) -> Result<(), String> {
    let mut renderer = MetalRenderer::new();
    renderer.render_to_png(draw_list, width_pt, height_pt, scale, out_path)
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
    let ui = LuaUi::new(script_path.clone(), project_root.clone(), runtime.clone(), server.clone(), wake)?;

    APP_CTX.with(|c| {
        *c.borrow_mut() = Some(AppLaunchCtx { script_path, project_root, runtime, server, platform: ui.platform() });
    });

    let frame = CGRect { origin: CGPoint { x: 0.0, y: 0.0 }, size: CGSize { width: 1240.0, height: 800.0 } };
    let style = NSWindowStyleMask::Titled
        | NSWindowStyleMask::Closable
        | NSWindowStyleMask::Miniaturizable
        | NSWindowStyleMask::Resizable
        | NSWindowStyleMask::FullSizeContentView;

    let window = unsafe {
        NSWindow::initWithContentRect_styleMask_backing_defer(
            mtm.alloc(),
            frame,
            style,
            NSBackingStoreType::Buffered,
            false,
        )
    };
    window.setTitle(&NSString::from_str("OpenIDEA"));
    window.setTitlebarAppearsTransparent(true);
    window.setTitleVisibility(NSWindowTitleVisibility::Hidden);
    window.setAcceptsMouseMovedEvents(true);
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

    SECONDARY_WINDOWS.with(|map| map.borrow_mut().clear());
    APP_CTX.with(|c| *c.borrow_mut() = None);
    ACTIVE_VIEW_PTR.store(0, Ordering::Release);
    Ok(())
}

fn add_app_menu(menubar: &NSMenu, mtm: MainThreadMarker) {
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
}

fn install_menu_bar(app: &NSApplication, mtm: MainThreadMarker) {
    let menubar = NSMenu::new(mtm);
    add_app_menu(&menubar, mtm);
    app.setMainMenu(Some(&menubar));
}
