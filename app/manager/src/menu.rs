use super::Panel;
use gpui::{ActivationPolicy, App, Global, QuitMode};
use objc2::{
    AnyThread, DefinedClass, MainThreadOnly, define_class, msg_send, rc::Retained,
    runtime::AnyObject, sel,
};
use objc2_app_kit::{
    NSImage, NSMenu, NSMenuItem, NSStatusBar, NSStatusItem, NSVariableStatusItemLength,
};
use objc2_foundation::{MainThreadMarker, NSData, NSObject, NSSize, NSString, ns_string};

enum Action {
    Show,
    Quit,
}

define_class!(
    #[unsafe(super=NSObject)]
    #[thread_kind=MainThreadOnly]
    #[name="DeskCatMenuTarget"]
    #[ivars=async_channel::Sender<Action>]
    struct Target;

    impl Target {
        #[unsafe(method(openPanel:))]
        fn open_panel(&self,_sender:&AnyObject){let _=self.ivars().try_send(Action::Show);}
        #[unsafe(method(quitDeskCat:))]
        fn quit_deskcat(&self,_sender:&AnyObject){let _=self.ivars().try_send(Action::Quit);}
    }
);

pub(super) struct MenuBar {
    item: Retained<NSStatusItem>,
    open: Retained<NSMenuItem>,
    quit: Retained<NSMenuItem>,
    _target: Retained<Target>,
}
impl Global for MenuBar {}

pub fn translate(cx: &mut App, open: &str, quit: &str) {
    if let Some(bar) = cx.try_global::<MenuBar>() {
        bar.open.setTitle(&NSString::from_str(open));
        bar.quit.setTitle(&NSString::from_str(quit));
    }
}

pub fn resident(cx: &App) -> bool {
    cx.try_global::<MenuBar>()
        .is_some_and(|bar| bar.item.isVisible())
}

/// Returns the effective residency, including a failed status item installation.
pub fn set_resident(cx: &mut App, on: bool) -> bool {
    let was_resident = resident(cx);
    if let Some(bar) = cx.try_global::<MenuBar>() {
        bar.item.setVisible(on);
    } else if on {
        install(cx);
    }
    let enabled = resident(cx);
    if enabled {
        cx.set_activation_policy(ActivationPolicy::Accessory);
        cx.set_quit_mode(QuitMode::Explicit);
    } else {
        cx.set_activation_policy(ActivationPolicy::Regular);
        cx.set_quit_mode(QuitMode::LastWindowClosed);
        if was_resident {
            cx.activate(true);
        }
    }
    enabled
}

pub fn show(cx: &mut App) -> bool {
    let Some(panel) = cx
        .windows()
        .into_iter()
        .find_map(|handle| handle.downcast::<Panel>())
    else {
        return false;
    };
    cx.activate(true);
    panel
        .update(cx, |_, window, _| window.activate_window())
        .is_ok()
}

pub fn install(cx: &mut App) -> bool {
    if let Some(bar) = cx.try_global::<MenuBar>() {
        bar.item.setVisible(true);
        return resident(cx);
    }
    let mtm = MainThreadMarker::new().expect("AppKit main thread");
    let bar = NSStatusBar::systemStatusBar();
    let item = bar.statusItemWithLength(NSVariableStatusItemLength);
    let Some(button) = item.button(mtm) else {
        bar.removeStatusItem(&item);
        return false;
    };
    let name = ns_string!("DeskCat");
    let data = NSData::with_bytes(include_bytes!("../MenuCat.png"));
    if let Some(icon) = NSImage::initWithData(NSImage::alloc(), &data) {
        icon.setSize(NSSize::new(18., 18.));
        icon.setTemplate(true);
        button.setImage(Some(&icon));
    } else {
        button.setTitle(name);
    }
    button.setToolTip(Some(name));
    let menu = NSMenu::new(mtm);
    let (sender, events) = async_channel::unbounded();
    let allocated = Target::alloc(mtm).set_ivars(sender);
    // NSObject init returns the same target. NSMenuItem holds it weakly; MenuBar retains it.
    let target: Retained<Target> = unsafe { msg_send![super(allocated), init] };
    let (open, quit) = unsafe {
        let open = menu.addItemWithTitle_action_keyEquivalent(
            ns_string!("DeskCat 관리 창 열기"),
            Some(sel!(openPanel:)),
            ns_string!(""),
        );
        open.setTarget(Some(&target));
        menu.addItem(&NSMenuItem::separatorItem(mtm));
        let quit = menu.addItemWithTitle_action_keyEquivalent(
            ns_string!("DeskCat 종료"),
            Some(sel!(quitDeskCat:)),
            ns_string!("q"),
        );
        quit.setTarget(Some(&target));
        (open, quit)
    };
    item.setMenu(Some(&menu));
    cx.set_global(MenuBar {
        item,
        open,
        quit,
        _target: target,
    });
    cx.spawn(async move |cx| {
        while let Ok(action) = events.recv().await {
            match action {
                Action::Show => cx.update(|cx| {
                    show(cx);
                }),
                Action::Quit => {
                    cx.update(|cx| cx.quit());
                    break;
                }
            }
        }
    })
    .detach();
    resident(cx)
}
