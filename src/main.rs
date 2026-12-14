use std::{error::Error, process::ExitCode};

#[cfg(target_os = "linux")]
use std::{collections::HashSet, sync::Arc, time::Instant};

#[cfg(target_os = "linux")]
use smithay::{
    backend::{
        SwapBuffersError,
        renderer::{
            Color32F, Frame, Renderer,
            element::{Element, Id},
            gles::GlesRenderer,
            utils::{draw_render_elements, on_commit_buffer_handler},
        },
        winit::{WinitEvent, WinitGraphicsBackend, init_from_attributes},
    },
    delegate_compositor, delegate_shm, delegate_xdg_shell,
    desktop::{Space, Window},
    input::{SeatHandler, SeatState},
    reexports::{
        calloop::{EventLoop, Interest, Mode, PostAction, generic::Generic},
        wayland_server::{
            Client, Display, Resource,
            backend::ClientData,
            protocol::{
                wl_buffer::WlBuffer, wl_output::WlOutput, wl_seat::WlSeat, wl_surface::WlSurface,
            },
        },
        winit::{dpi::PhysicalSize, window::Window as WinitWindow},
    },
    utils::{Logical, Point, Rectangle, Serial, Size, Transform},
    wayland::{
        buffer::BufferHandler,
        compositor::{
            BufferAssignment, CompositorClientState, CompositorHandler, CompositorState,
            SurfaceAttributes, TraversalAction, get_parent, is_sync_subsurface, with_states,
            with_surface_tree_downward,
        },
        shell::xdg::{
            PopupSurface, PositionerState, ToplevelSurface, XdgShellHandler, XdgShellState,
            XdgToplevelSurfaceData,
        },
        shm::{ShmHandler, ShmState},
        socket::ListeningSocketSource,
    },
};

#[cfg(target_os = "linux")]
struct State {
    backend: WinitGraphicsBackend<GlesRenderer>,
    compositor_state: CompositorState,
    shm_state: ShmState,
    xdg_shell_state: XdgShellState,
    space: Space<Window>,
    seat_state: SeatState<Self>,
    exit: Option<Result<(), SwapBuffersError>>,
}

#[cfg(target_os = "linux")]
#[derive(Default)]
struct ClientState {
    compositor_state: CompositorClientState,
}

#[cfg(target_os = "linux")]
impl ClientData for ClientState {}

#[cfg(target_os = "linux")]
fn cascade_position(
    previous: Option<Point<i32, Logical>>,
    available: Size<i32, Logical>,
) -> Point<i32, Logical> {
    const STEP: i32 = 32;
    let next = |offset: i32, limit: i32| {
        if limit - offset >= STEP {
            offset + STEP
        } else {
            STEP.min(limit)
        }
    };
    let previous = previous.unwrap_or_default();
    (next(previous.x, available.w), next(previous.y, available.h)).into()
}

#[cfg(target_os = "linux")]
#[test]
fn cascade_advances_and_wraps_at_the_edges() {
    let available = (80, 80).into();
    let first = cascade_position(None, available);
    let second = cascade_position(Some(first), available);
    assert_eq!(first, (32, 32).into());
    assert_eq!(second, (64, 64).into());
    assert_eq!(cascade_position(Some(second), available), first);
}

#[cfg(target_os = "linux")]
#[test]
fn cascade_uses_the_remaining_axis_for_wide_windows() {
    let previous = Some((32, 32).into());
    assert_eq!(cascade_position(previous, (0, 100).into()), (0, 64).into());
    assert_eq!(cascade_position(previous, (10, 0).into()), (10, 0).into());
}

#[cfg(target_os = "linux")]
impl State {
    fn mapped_window(&self, surface: &WlSurface) -> Option<&Window> {
        self.space.elements().find(|window| {
            window
                .toplevel()
                .is_some_and(|top| top.wl_surface() == surface)
        })
    }

    fn unmap_window(&mut self, surface: &WlSurface) -> bool {
        let Some(window) = self.mapped_window(surface).cloned() else {
            return false;
        };
        self.space.unmap_elem(&window);
        self.backend.window().request_redraw();
        true
    }

    fn map_window(&mut self, toplevel: ToplevelSurface) {
        let window = Window::new_wayland_window(toplevel);
        window.on_commit();
        let previous = self
            .space
            .elements()
            .next_back()
            .and_then(|top| self.space.element_location(top));
        let available = self.backend.window_size().to_logical(1) - window.geometry().size;
        self.space
            .map_element(window, cascade_position(previous, available), false);
    }
}

#[cfg(target_os = "linux")]
impl CompositorHandler for State {
    fn compositor_state(&mut self) -> &mut CompositorState {
        &mut self.compositor_state
    }

    fn client_compositor_state<'a>(&self, client: &'a Client) -> &'a CompositorClientState {
        &client.get_data::<ClientState>().unwrap().compositor_state
    }

    fn commit(&mut self, surface: &WlSurface) {
        let Some(toplevel) = self
            .xdg_shell_state
            .toplevel_surfaces()
            .iter()
            .find(|toplevel| toplevel.wl_surface() == surface)
        else {
            on_commit_buffer_handler::<Self>(surface);
            if !is_sync_subsurface(surface)
                && let Some(mut root) = get_parent(surface)
            {
                while let Some(parent) = get_parent(&root) {
                    root = parent;
                }
                if let Some(window) = self.mapped_window(&root) {
                    window.on_commit();
                    self.backend.window().request_redraw();
                }
            }
            return;
        };

        // Check the attachment before the renderer consumes it.
        let (has_attachment, removes_buffer) = with_states(surface, |states| {
            let mut attributes = states.cached_state.get::<SurfaceAttributes>();
            let buffer = &attributes.current().buffer;
            (
                matches!(buffer, Some(BufferAssignment::NewBuffer(_))),
                matches!(buffer, Some(BufferAssignment::Removed)),
            )
        });

        if has_attachment && !toplevel.ensure_configured() {
            return;
        }
        if !has_attachment && !toplevel.is_initial_configure_sent() {
            toplevel.send_configure();
        }

        on_commit_buffer_handler::<Self>(surface);
        if removes_buffer {
            if !self.unmap_window(surface) {
                return;
            }
            // Unmapping invalidates the old configure and its acknowledgement.
            with_states(surface, |states| {
                if let Some(role) = states.data_map.get::<XdgToplevelSurfaceData>()
                    && let Ok(mut role) = role.lock()
                {
                    *role = Default::default();
                }
            });
        } else if let Some(window) = self.mapped_window(surface) {
            window.on_commit();
            self.backend.window().request_redraw();
        } else if has_attachment {
            self.map_window(toplevel.clone());
            self.backend.window().request_redraw();
        }
    }

    fn destroyed(&mut self, surface: &WlSurface) {
        if !self.unmap_window(surface) && get_parent(surface).is_some() {
            self.backend.window().request_redraw();
        }
    }
}

#[cfg(target_os = "linux")]
impl ShmHandler for State {
    fn shm_state(&self) -> &ShmState {
        &self.shm_state
    }
}

#[cfg(target_os = "linux")]
impl BufferHandler for State {
    fn buffer_destroyed(&mut self, _buffer: &WlBuffer) {}
}

// Smithay's XDG popup dispatch requires a seat handler even with an empty seat state.
#[cfg(target_os = "linux")]
impl SeatHandler for State {
    type KeyboardFocus = WlSurface;
    type PointerFocus = WlSurface;
    type TouchFocus = WlSurface;

    fn seat_state(&mut self) -> &mut SeatState<Self> {
        &mut self.seat_state
    }
}

#[cfg(target_os = "linux")]
impl XdgShellHandler for State {
    fn xdg_shell_state(&mut self) -> &mut XdgShellState {
        &mut self.xdg_shell_state
    }

    fn new_toplevel(&mut self, surface: ToplevelSurface) {
        eprintln!(
            "Osqira: created XDG toplevel {}",
            surface.xdg_toplevel().id()
        );
    }

    fn toplevel_destroyed(&mut self, surface: ToplevelSurface) {
        self.unmap_window(surface.wl_surface());
        eprintln!(
            "Osqira: destroyed XDG toplevel {}",
            surface.xdg_toplevel().id()
        );
    }

    fn new_popup(&mut self, surface: PopupSurface, _positioner: PositionerState) {
        surface.send_popup_done();
    }

    fn grab(&mut self, _surface: PopupSurface, _seat: WlSeat, _serial: Serial) {}

    fn reposition_request(
        &mut self,
        _surface: PopupSurface,
        _positioner: PositionerState,
        _token: u32,
    ) {
    }

    fn maximize_request(&mut self, surface: ToplevelSurface) {
        configure_existing_toplevel(&surface);
    }

    fn unmaximize_request(&mut self, surface: ToplevelSurface) {
        configure_existing_toplevel(&surface);
    }

    fn fullscreen_request(&mut self, surface: ToplevelSurface, _output: Option<WlOutput>) {
        configure_existing_toplevel(&surface);
    }

    fn unfullscreen_request(&mut self, surface: ToplevelSurface) {
        configure_existing_toplevel(&surface);
    }
}

#[cfg(target_os = "linux")]
fn configure_existing_toplevel(surface: &ToplevelSurface) {
    // The first configure must wait for a bufferless commit.
    if surface.is_initial_configure_sent() {
        surface.send_configure();
    }
}

#[cfg(target_os = "linux")]
delegate_compositor!(State);
#[cfg(target_os = "linux")]
delegate_shm!(State);
#[cfg(target_os = "linux")]
delegate_xdg_shell!(State);

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Osqira: {error}");
            let mut cause = error.source();
            while let Some(error) = cause {
                eprintln!("  {error}");
                cause = error.source();
            }
            ExitCode::FAILURE
        }
    }
}

#[cfg(target_os = "linux")]
fn run() -> Result<(), Box<dyn Error>> {
    let _egl = unsafe { libloading::Library::new("libEGL.so.1") }
        .map_err(|error| format!("could not load libEGL.so.1: {error}"))?;
    let attributes = WinitWindow::default_attributes()
        .with_title("Osqira")
        .with_inner_size(PhysicalSize::new(1280, 800))
        .with_resizable(true);
    let (backend, window_events) = init_from_attributes::<GlesRenderer>(attributes)?;

    let mut event_loop = EventLoop::try_new()?;
    let handle = event_loop.handle();
    let start = Instant::now();
    backend.window().request_redraw();
    handle.insert_source(window_events, move |event, _, state: &mut State| {
        if state.exit.is_some() {
            return;
        }

        match event {
            WinitEvent::CloseRequested => state.exit = Some(Ok(())),
            WinitEvent::Resized { .. } => state.backend.window().request_redraw(),
            WinitEvent::Redraw => {
                if let Err(error) = redraw(&mut state.backend, &state.space, start) {
                    state.exit = Some(Err(error));
                }
            }
            _ => {}
        }
    })?;

    let display = Display::<State>::new()?;
    let mut display_handle = display.handle();
    let mut state = State {
        backend,
        compositor_state: CompositorState::new::<State>(&display_handle),
        shm_state: ShmState::new::<State>(&display_handle, []),
        xdg_shell_state: XdgShellState::new_with_capabilities::<State>(&display_handle, []),
        space: Space::default(),
        seat_state: SeatState::new(),
        exit: None,
    };
    let socket = ListeningSocketSource::new_auto()?;
    let socket_name = socket.socket_name().to_string_lossy().into_owned();
    let mut client_registration = display_handle.clone();
    handle.insert_source(socket, move |stream, _, _| {
        if let Err(error) =
            client_registration.insert_client(stream, Arc::new(ClientState::default()))
        {
            eprintln!("Osqira: could not register Wayland client: {error}");
        }
    })?;
    handle.insert_source(
        Generic::new(display, Interest::READ, Mode::Level),
        |_, display, state| {
            // SAFETY: Dispatch keeps the registered display and its file descriptor alive.
            let display = unsafe { display.get_mut() };
            display.dispatch_clients(state)?;
            Ok(PostAction::Continue)
        },
    )?;
    eprintln!("Osqira: listening on Wayland socket {socket_name}");

    loop {
        event_loop.dispatch(None, &mut state)?;
        if let Some(result) = state.exit {
            return result.map_err(Into::into);
        }
        display_handle.flush_clients()?;
    }
}

#[cfg(target_os = "linux")]
fn redraw(
    backend: &mut WinitGraphicsBackend<GlesRenderer>,
    space: &Space<Window>,
    start: Instant,
) -> Result<(), SwapBuffersError> {
    let size = backend.window_size();
    if size.is_empty() {
        return Ok(());
    }

    let bounds = Rectangle::from_size(size);
    let scale = 1.0;
    let elements = {
        let (renderer, mut framebuffer) = backend.bind()?;
        let elements =
            space.render_elements_for_region(renderer, &bounds.to_logical(1), scale, 1.0);
        // EGL window buffers use a bottom-left origin.
        let mut frame = renderer.render(&mut framebuffer, size, Transform::Flipped180)?;
        frame.clear(Color32F::new(0.055, 0.063, 0.078, 1.0), &[bounds])?;
        draw_render_elements::<GlesRenderer, _, _>(&mut frame, scale, &elements, &[bounds])?;
        let _ = frame.finish()?;
        elements
    };

    backend.submit(None)?;
    let time = start.elapsed().as_millis() as u32;
    let on_screen: HashSet<_> = elements
        .iter()
        .filter(|element| element.geometry(scale.into()).overlaps(bounds))
        .map(Element::id)
        .collect();
    for toplevel in space.elements().filter_map(Window::toplevel) {
        with_surface_tree_downward(
            toplevel.wl_surface(),
            (),
            |_, _, &()| TraversalAction::DoChildren(()),
            |surface, states, &()| {
                if on_screen.contains(&Id::from(surface)) {
                    for callback in states
                        .cached_state
                        .get::<SurfaceAttributes>()
                        .current()
                        .frame_callbacks
                        .drain(..)
                    {
                        callback.done(time);
                    }
                }
            },
            |_, _, &()| true,
        );
    }
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn run() -> Result<(), Box<dyn Error>> {
    Err("the Winit backend requires a Linux Wayland or X11 session".into())
}
