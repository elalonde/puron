//! The puron-applet program: a COSMIC panel applet that shows sensor
//! readings on its panel button and lists them in a popup.
//!
//! Two threads do the work. The event loop of `app::run` runs on its own
//! thread; it owns the `App` state, the engine and the config. libcosmic
//! runs on the main thread and draws the panel button (`panel`) and the
//! popup (`popup`) from the `View` that the loop sends after each event.
//! Clicks in the popup go back to the loop as `Source::Ui` events. When
//! libcosmic's run returns (the panel removed the applet or closed its
//! connection), `main` sends `Event::Stop`; the loop then shuts the
//! engine down and exits the process.

use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};

use cosmic::app::{Core, Task};
use cosmic::iced::futures::channel::mpsc::{unbounded, UnboundedReceiver};
use cosmic::iced::futures::stream::{self, BoxStream, StreamExt};
use cosmic::iced::platform_specific::shell::commands::popup::{destroy_popup, get_popup};
use cosmic::iced::window::Id;
use cosmic::iced::Subscription;
use cosmic::Element;
use puron_applet::app::{self, App, Event, Output, Page, Programs, Source};
use puron_applet::view::View;
use puron_applet::{about, panel, popup, settings};
use puron_config::Config;
use puron_engine::clock::SystemClock;
use puron_engine::engine::Engine;

/// The libcosmic application's messages: a new view from the event loop,
/// a press on the panel button, a click in the popup's temperatures, on
/// its About page or on its Settings page, the popup window closed by the
/// compositor, a text from the event loop to put on the clipboard, and a
/// request of a panel item's hover text to open or close its tooltip
/// surface, which libcosmic carries out.
#[derive(Clone, Debug)]
enum Msg {
    View(Box<View>),
    Toggle,
    Clicked(popup::Clicked),
    PopupClosed(Id),
    AboutClicked(about::Clicked),
    SettingsClicked(settings::Clicked),
    Copy(String),
    Surface(cosmic::surface::Action<Msg>),
}

/// What the event loop sends to the toolkit: a new view after each
/// event, and the text of "Copy details" for the clipboard.
enum FromLoop {
    View(Box<View>),
    Copy(String),
}

/// The receiving end of the channel from the event loop. `main` stores
/// it before the toolkit starts; `views` takes it on the subscription's
/// first run, and any later run gets a stream that never yields.
static VIEWS: Mutex<Option<UnboundedReceiver<FromLoop>>> = Mutex::new(None);

fn views() -> BoxStream<'static, Msg> {
    match VIEWS.lock().unwrap().take() {
        Some(rx) => rx
            .map(|m| match m {
                FromLoop::View(v) => Msg::View(v),
                FromLoop::Copy(t) => Msg::Copy(t),
            })
            .boxed(),
        None => stream::pending().boxed(),
    }
}

/// The libcosmic application. Besides the latest `View`, it keeps only
/// the window ID of the open popup; `tx` carries popup clicks to the
/// event loop.
struct Applet {
    core: Core,
    tx: Sender<(Source, Event)>,
    view: View,
    popup_id: Option<Id>,
}

impl Applet {
    fn popup_plan(&self) -> Option<popup::Plan> {
        self.view.popup_plan(&panel::Place::of(&self.core.applet))
    }

    fn send(&self, e: popup::Event) {
        let event = match e {
            popup::Event::PinClick(id) => Event::PinClick(id),
            popup::Event::HomepageLink => Event::HomepageLink,
            popup::Event::Settings => Event::Settings,
            popup::Event::Edit(e) => Event::Edit(e),
            popup::Event::About => Event::About,
            popup::Event::Back => Event::Back,
            popup::Event::OpenLink(url) => Event::OpenLink(url),
            popup::Event::CopyDetails => Event::CopyDetails,
        };
        let _ = self.tx.send((Source::Ui, event));
    }

    /// Closes the popup, and tells the event loop, which takes the text
    /// still typed on the Settings page.
    fn close(&mut self) -> Task<Msg> {
        match self.popup_id.take() {
            Some(id) => {
                let _ = self.tx.send((Source::Ui, Event::PopupClosed));
                destroy_popup(id)
            }
            None => Task::none(),
        }
    }
}

impl cosmic::Application for Applet {
    type Executor = cosmic::SingleThreadExecutor;
    type Flags = Sender<(Source, Event)>;
    type Message = Msg;
    /// libcosmic keeps its own state under this ID. It differs from the
    /// ID that `puron_config` stores the settings under, so libcosmic's
    /// entries never mix with the applet's settings.
    const APP_ID: &'static str = "io.github.elalonde.Puron.Applet";

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(core: Core, tx: Self::Flags) -> (Self, Task<Msg>) {
        let applet = Applet {
            core,
            tx,
            view: View::new(),
            popup_id: None,
        };
        (applet, Task::none())
    }

    fn on_close_requested(&self, id: Id) -> Option<Msg> {
        Some(Msg::PopupClosed(id))
    }

    fn subscription(&self) -> Subscription<Msg> {
        Subscription::run(views)
    }

    fn update(&mut self, message: Msg) -> Task<Msg> {
        match message {
            Msg::View(v) => {
                self.view = *v;
            }
            Msg::Toggle => {
                if self.popup_id.is_some() {
                    return self.close();
                }
                let Some(main) = self.core.main_window_id() else {
                    return Task::none();
                };
                // The popup always opens on the temperatures. The view is
                // switched here too, so that the first drawing does not
                // show another page before the event loop's new view
                // arrives.
                let _ = self.tx.send((Source::Ui, Event::PopupOpened));
                self.view.page = Page::Temperatures;
                self.view.about = None;
                self.view.settings_page = None;
                let id = Id::unique();
                self.popup_id = Some(id);
                let mut settings = self
                    .core
                    .applet
                    .get_popup_settings(main, id, None, None, None);
                settings.positioner.size_limits =
                    popup::limits(popup::MAX_WIDTH).min_width(popup::WIDTH);
                return get_popup(settings);
            }
            Msg::Clicked(clicked) => {
                let Some(plan) = self.popup_plan() else {
                    return Task::none();
                };
                let reply = popup::clicked(&plan, clicked);
                if let Some(e) = reply.event {
                    self.send(e);
                }
                if reply.close {
                    return self.close();
                }
            }
            Msg::PopupClosed(id) => {
                if self.popup_id == Some(id) {
                    self.popup_id = None;
                    let _ = self.tx.send((Source::Ui, Event::PopupClosed));
                }
            }
            Msg::SettingsClicked(clicked) => {
                let Some(plan) = self.view.settings_page.as_ref() else {
                    return Task::none();
                };
                let reply = settings::clicked(plan, clicked);
                if let Some(e) = reply.event {
                    self.send(e);
                }
                if reply.close {
                    return self.close();
                }
            }
            Msg::AboutClicked(clicked) => {
                let Some(plan) = self.view.about.as_ref() else {
                    return Task::none();
                };
                let reply = about::clicked(plan, clicked);
                if let Some(e) = reply.event {
                    self.send(e);
                }
                if reply.close {
                    return self.close();
                }
            }
            // A clipboard that cannot be written leaves nothing to show:
            // the page stays as it is.
            Msg::Copy(text) => return cosmic::iced::clipboard::write(text),
            Msg::Surface(action) => {
                return cosmic::task::message(cosmic::Action::Surface(action));
            }
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Msg> {
        let ctx = &self.core.applet;
        let place = panel::Place::of(ctx);
        let plan = self.view.panel_plan(&place);
        let hovering = panel::Hovering {
            context: ctx,
            popup_open: self.popup_id.is_some(),
            on_surface: Msg::Surface,
        };
        let b = panel::button(&plan, &place, Msg::Toggle, &hovering);
        ctx.autosize_window(b).into()
    }

    fn view_window(&self, id: Id) -> Element<'_, Msg> {
        match (self.popup_id == Some(id), self.popup_plan()) {
            (true, Some(plan)) => {
                // The About page and the Settings page take the width that
                // the temperatures have, in the same surface.
                let content = match (self.view.page, &self.view.about, &self.view.settings_page) {
                    (Page::About, Some(about), _) => about::view(about).map(Msg::AboutClicked),
                    (Page::Settings, _, Some(page)) => {
                        settings::view(page).map(Msg::SettingsClicked)
                    }
                    _ => popup::view(&plan).map(Msg::Clicked),
                };
                let width = self.view.popup_width(&panel::Place::of(&self.core.applet));
                self.core
                    .applet
                    .popup_container(content)
                    .limits(popup::limits(width))
                    .into()
            }
            _ => cosmic::widget::Space::new().into(),
        }
    }

    fn style(&self) -> Option<cosmic::iced::theme::Style> {
        Some(cosmic::applet::style())
    }
}

fn main() {
    puron_applet::start();

    let (tx, rx) = mpsc::channel();
    let (vtx, vrx) = unbounded();
    *VIEWS.lock().unwrap() = Some(vrx);

    let engine = Arc::new(Engine::new(SystemClock::new()));
    let config = Config::user();
    let state = App::new(engine, config, Programs::production());
    let loop_tx = tx.clone();
    let event_loop = std::thread::spawn(move || {
        app::run(state, loop_tx, rx, move |_, a: &App, out: &[Output]| {
            for o in out {
                if let Output::Copy(text) = o {
                    let _ = vtx.unbounded_send(FromLoop::Copy(text.clone()));
                }
            }
            let _ = vtx.unbounded_send(FromLoop::View(Box::new(View::of(a))));
        })
    });

    // The toolkit panics when it cannot start, for example without a
    // display. The panic is caught so that the code below still stops the
    // event loop, which shuts the engine down.
    let ui_tx = tx.clone();
    let _ = std::panic::catch_unwind(move || cosmic::applet::run::<Applet>(ui_tx));
    // The toolkit has returned: ask the event loop to stop. The loop exits
    // the process with status 0 once the engine's shutdown has returned.
    let _ = tx.send((Source::Stop, Event::Stop));
    // `app::run` never returns; it exits the process itself. `join`
    // therefore returns only when the loop thread has panicked (the
    // release profile unwinds on panic). The engine was then not shut
    // down, and the process exits with status 1.
    let code = if event_loop.join().is_err() { 1 } else { 0 };
    std::process::exit(code);
}
