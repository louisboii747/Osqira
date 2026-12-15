use std::{error::Error, process::ExitCode};

#[cfg(target_os = "linux")]
use std::{collections::HashSet, sync::Arc, time::Instant};

#[cfg(target_os = "linux")]
use smithay::{
    backend::{
        SwapBuffersError,
        input::{
            AbsolutePositionEvent, Axis, ButtonState, Event, InputEvent, KeyState,
            KeyboardKeyEvent, PointerAxisEvent, PointerButtonEvent,
        },
        renderer::{
            Color32F, Frame, Renderer,
            element::{Element, Id},
            gles::GlesRenderer,
            utils::{draw_render_elements, on_commit_buffer_handler, with_renderer_surface_state},
        },
        winit::{WinitEvent, WinitGraphicsBackend, WinitInput, init_from_attributes},
    },
    delegate_compositor, delegate_seat, delegate_shm, delegate_xdg_shell,
    desktop::{Space, Window, WindowSurfaceType},
    input::{
        Seat, SeatHandler, SeatState,
        keyboard::{FilterResult, KeyboardHandle, Keycode},
        pointer::{
            AxisFrame, ButtonEvent, ClickGrab, Focus, GestureHoldBeginEvent, GestureHoldEndEvent,
            GesturePinchBeginEvent, GesturePinchEndEvent, GesturePinchUpdateEvent,
            GestureSwipeBeginEvent, GestureSwipeEndEvent, GestureSwipeUpdateEvent, GrabStartData,
            MotionEvent, PointerGrab, PointerHandle, PointerInnerHandle, RelativeMotionEvent,
        },
    },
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
    utils::{Clock, Logical, Monotonic, Point, Rectangle, SERIAL_COUNTER, Serial, Size, Transform},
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
    keyboard: KeyboardHandle<Self>,
    pointer: PointerHandle<Self>,
    keys: Vec<Keycode>,
    buttons: Vec<u32>,
    pointer_position: Option<Point<f64, Logical>>,
    scene_changed: bool,
    pointer_target: Option<(WlSurface, Point<f64, Logical>)>,
    host_focused: bool,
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
        self.scene_changed = true;
        if self.keyboard.current_focus().as_ref() == Some(surface) {
            self.set_focus(None, SERIAL_COUNTER.next_serial());
        }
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
fn update_pressed<T: PartialEq>(pressed: &mut Vec<T>, code: T, down: bool) -> bool {
    match (pressed.iter().position(|item| *item == code), down) {
        (None, true) => pressed.push(code),
        (Some(index), false) => {
            pressed.swap_remove(index);
        }
        _ => return false,
    }
    true
}

#[cfg(target_os = "linux")]
#[test]
fn pressed_state_filters_duplicates_and_late_releases() {
    let mut keys = Vec::new();
    assert!(update_pressed(&mut keys, 1, true));
    assert!(!update_pressed(&mut keys, 1, true));
    assert!(update_pressed(&mut keys, 2, true));
    assert!(update_pressed(&mut keys, 1, false));
    assert_eq!(keys, [2]);
    keys.clear();
    assert!(!update_pressed(&mut keys, 2, false));
    assert!(update_pressed(&mut keys, 2, true));
}

#[cfg(target_os = "linux")]
struct MoveGrab {
    start: GrabStartData<State>,
    window: Window,
    origin: Point<i32, Logical>,
    above: Vec<Window>,
}

#[cfg(target_os = "linux")]
fn move_position(
    origin: Point<i32, Logical>,
    press: Point<f64, Logical>,
    location: Point<f64, Logical>,
) -> Point<i32, Logical> {
    origin + (location - press).to_i32_round()
}

#[cfg(target_os = "linux")]
#[test]
fn move_preserves_press_offset_and_accumulates_fractional_motion() {
    let origin = (32, 48).into();
    let press = (52.25, 60.75).into();
    assert_eq!(move_position(origin, press, (52.65, 60.35).into()), origin);
    assert_eq!(
        move_position(origin, press, (53.05, 59.95).into()),
        (33, 47).into()
    );
    assert_eq!(
        move_position(origin, press, (2.25, 5.75).into()),
        (-18, -7).into()
    );
}

#[cfg(target_os = "linux")]
impl MoveGrab {
    fn reposition(&mut self, state: &mut State, location: Point<f64, Logical>) {
        let space = &mut state.space;
        let Some(current) = space.element_location(&self.window) else {
            return;
        };
        let next = move_position(self.origin, self.start.location, location);
        if next == current {
            return;
        }
        self.above.extend(
            space
                .elements()
                .rev()
                .take_while(|window| *window != &self.window)
                .cloned(),
        );
        space.map_element(self.window.clone(), next, false);
        while let Some(window) = self.above.pop() {
            space.raise_element(&window, false);
        }
        state.backend.window().request_redraw();
    }
}

#[cfg(target_os = "linux")]
impl PointerGrab<State> for MoveGrab {
    fn motion(
        &mut self,
        data: &mut State,
        handle: &mut PointerInnerHandle<'_, State>,
        _focus: Option<(WlSurface, Point<f64, Logical>)>,
        event: &MotionEvent,
    ) {
        handle.motion(data, None, event);
        self.reposition(data, event.location);
    }

    fn relative_motion(
        &mut self,
        data: &mut State,
        handle: &mut PointerInnerHandle<'_, State>,
        _focus: Option<(WlSurface, Point<f64, Logical>)>,
        event: &RelativeMotionEvent,
    ) {
        handle.relative_motion(data, None, event);
    }

    fn button(
        &mut self,
        data: &mut State,
        handle: &mut PointerInnerHandle<'_, State>,
        event: &ButtonEvent,
    ) {
        handle.button(data, event);
        if event.button == self.start.button && event.state == ButtonState::Released {
            handle.unset_grab(self, data, event.serial, event.time, false);
        }
    }

    fn axis(
        &mut self,
        data: &mut State,
        handle: &mut PointerInnerHandle<'_, State>,
        frame: AxisFrame,
    ) {
        handle.axis(data, frame);
    }

    fn frame(&mut self, data: &mut State, handle: &mut PointerInnerHandle<'_, State>) {
        handle.frame(data);
    }

    fn gesture_swipe_begin(
        &mut self,
        data: &mut State,
        handle: &mut PointerInnerHandle<'_, State>,
        event: &GestureSwipeBeginEvent,
    ) {
        handle.gesture_swipe_begin(data, event);
    }

    fn gesture_swipe_update(
        &mut self,
        data: &mut State,
        handle: &mut PointerInnerHandle<'_, State>,
        event: &GestureSwipeUpdateEvent,
    ) {
        handle.gesture_swipe_update(data, event);
    }

    fn gesture_swipe_end(
        &mut self,
        data: &mut State,
        handle: &mut PointerInnerHandle<'_, State>,
        event: &GestureSwipeEndEvent,
    ) {
        handle.gesture_swipe_end(data, event);
    }

    fn gesture_pinch_begin(
        &mut self,
        data: &mut State,
        handle: &mut PointerInnerHandle<'_, State>,
        event: &GesturePinchBeginEvent,
    ) {
        handle.gesture_pinch_begin(data, event);
    }

    fn gesture_pinch_update(
        &mut self,
        data: &mut State,
        handle: &mut PointerInnerHandle<'_, State>,
        event: &GesturePinchUpdateEvent,
    ) {
        handle.gesture_pinch_update(data, event);
    }

    fn gesture_pinch_end(
        &mut self,
        data: &mut State,
        handle: &mut PointerInnerHandle<'_, State>,
        event: &GesturePinchEndEvent,
    ) {
        handle.gesture_pinch_end(data, event);
    }

    fn gesture_hold_begin(
        &mut self,
        data: &mut State,
        handle: &mut PointerInnerHandle<'_, State>,
        event: &GestureHoldBeginEvent,
    ) {
        handle.gesture_hold_begin(data, event);
    }

    fn gesture_hold_end(
        &mut self,
        data: &mut State,
        handle: &mut PointerInnerHandle<'_, State>,
        event: &GestureHoldEndEvent,
    ) {
        handle.gesture_hold_end(data, event);
    }

    fn start_data(&self) -> &GrabStartData<State> {
        &self.start
    }

    fn unset(&mut self, data: &mut State) {
        data.pointer_target = None;
    }
}

#[cfg(target_os = "linux")]
impl State {
    fn set_focus(&mut self, focus: Option<WlSurface>, serial: Serial) {
        let previous = self.keyboard.current_focus();
        if previous == focus {
            return;
        }
        for (surface, active) in [(previous.as_ref(), false), (focus.as_ref(), true)] {
            if let Some(window) = surface.and_then(|surface| self.mapped_window(surface))
                && window.set_activated(active)
                && let Some(top) = window.toplevel()
            {
                top.send_pending_configure();
            }
        }
        self.keyboard.clone().set_focus(self, focus, serial);
    }

    fn focus_under_pointer(&mut self, serial: Serial) {
        let selected = self
            .pointer_position
            .and_then(|position| self.space.element_under(position))
            .map(|(window, _)| window.clone());
        if let Some(window) = &selected
            && self.space.elements().next_back() != Some(window)
        {
            self.space.raise_element(window, false);
            self.backend.window().request_redraw();
        }
        let focus = selected
            .as_ref()
            .and_then(Window::toplevel)
            .map(|top| top.wl_surface().clone());
        self.set_focus(focus, serial);
    }

    fn pointer_motion(&mut self, location: Point<f64, Logical>, time: u32) {
        let target = if !self.host_focused {
            None
        } else if !self.buttons.is_empty() {
            self.pointer_target.clone()
        } else {
            self.space
                .element_under(location)
                .and_then(|(window, origin)| {
                    let (surface, offset) =
                        window.surface_under(location - origin.to_f64(), WindowSurfaceType::ALL)?;
                    Some((surface, (origin + offset).to_f64()))
                })
        };
        if target == self.pointer_target && self.pointer_position == Some(location) {
            return;
        }
        self.pointer_position = Some(location);
        self.pointer_target.clone_from(&target);
        let pointer = self.pointer.clone();
        pointer.motion(
            self,
            target,
            &MotionEvent {
                location,
                serial: SERIAL_COUNTER.next_serial(),
                time,
            },
        );
        pointer.frame(self);
    }

    fn window_for_surface(&self, surface: &WlSurface) -> Option<&Window> {
        let mut surface = surface.clone();
        loop {
            if !surface.is_alive()
                || !with_renderer_surface_state(&surface, |state| state.buffer().is_some())
                    .unwrap_or(false)
            {
                return None;
            }
            let Some(parent) = get_parent(&surface) else {
                return self.mapped_window(&surface);
            };
            surface = parent;
        }
    }

    fn refresh_pointer(&mut self) {
        let time = Clock::<Monotonic>::new().now().as_millis();
        if !self.buttons.is_empty() {
            if self.host_focused
                && self
                    .pointer_target
                    .as_ref()
                    .is_none_or(|(surface, _)| self.window_for_surface(surface).is_some())
            {
                return;
            }
            while let Some(button) = self.buttons.pop() {
                self.send_button(button, ButtonState::Released, time);
            }
        }
        if let Some(location) = self.pointer_position {
            self.pointer_motion(location, time);
        }
    }

    fn send_button(&mut self, button: u32, state: ButtonState, time: u32) {
        let serial = SERIAL_COUNTER.next_serial();
        let pointer = self.pointer.clone();
        if state == ButtonState::Pressed && self.buttons.len() == 1 {
            self.focus_under_pointer(serial);
        }
        pointer.button(
            self,
            &ButtonEvent {
                button,
                state,
                serial,
                time,
            },
        );
        pointer.frame(self);
    }

    fn send_key(&mut self, key: Keycode, state: KeyState, time: u32) {
        self.keyboard.clone().input(
            self,
            key,
            state,
            SERIAL_COUNTER.next_serial(),
            time,
            |_, _, _| FilterResult::<()>::Forward,
        );
    }

    fn host_focus(&mut self, focused: bool) {
        self.host_focused = focused;
        if !focused {
            let time = Clock::<Monotonic>::new().now().as_millis();
            while let Some(key) = self.keys.pop() {
                self.send_key(key, KeyState::Released, time);
            }
            self.set_focus(None, SERIAL_COUNTER.next_serial());
        }
        self.refresh_pointer();
    }

    fn input(&mut self, event: InputEvent<WinitInput>) {
        match event {
            InputEvent::PointerMotionAbsolute { event } => {
                self.pointer_motion((event.x(), event.y()).into(), event.time_msec());
            }
            _ if !self.host_focused => {}
            InputEvent::Keyboard { event } => {
                let key = event.key_code();
                if update_pressed(&mut self.keys, key, event.state() == KeyState::Pressed) {
                    self.send_key(key, event.state(), event.time_msec());
                }
            }
            InputEvent::PointerButton { event } => {
                let button = event.button_code();
                if update_pressed(
                    &mut self.buttons,
                    button,
                    event.state() == ButtonState::Pressed,
                ) {
                    self.send_button(button, event.state(), event.time_msec());
                    if self.buttons.is_empty() {
                        self.refresh_pointer();
                    }
                }
            }
            InputEvent::PointerAxis { event } => {
                const UNITS_PER_NOTCH: f64 = 15.0;
                let mut frame = AxisFrame::new(event.time_msec()).source(event.source());
                for axis in [Axis::Horizontal, Axis::Vertical] {
                    if let Some(value) = event.amount(axis) {
                        frame = frame.value(axis, value);
                    } else if let Some(steps) =
                        event.amount_v120(axis).filter(|value| *value != 0.0)
                    {
                        frame = frame
                            .value(axis, steps * UNITS_PER_NOTCH / 120.0)
                            .v120(axis, steps.round() as i32);
                    }
                }
                let pointer = self.pointer.clone();
                pointer.axis(self, frame);
                pointer.frame(self);
            }
            _ => {}
        }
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
        self.scene_changed = true;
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
        self.scene_changed = true;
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

    fn move_request(&mut self, surface: ToplevelSurface, seat: WlSeat, serial: Serial) {
        let Some(pointer) = Seat::<Self>::from_resource(&seat).and_then(|seat| seat.get_pointer())
        else {
            return;
        };
        if !self.host_focused || pointer != self.pointer {
            return;
        }
        let Some(Some(start)) = pointer.with_grab(|active, grab| {
            (active == serial && grab.is::<ClickGrab<Self>>()).then(|| grab.start_data().clone())
        }) else {
            return;
        };
        let Some((focus, _)) = &start.focus else {
            return;
        };
        let Some(window) = self.window_for_surface(focus) else {
            return;
        };
        if window.toplevel() != Some(&surface) || !self.buttons.contains(&start.button) {
            return;
        }
        let Some(origin) = self.space.element_location(window) else {
            return;
        };
        let mut grab = MoveGrab {
            start,
            window: window.clone(),
            origin,
            above: Vec::new(),
        };
        grab.reposition(self, pointer.current_location());
        pointer.set_grab(self, grab, serial, Focus::Clear);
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
delegate_seat!(State);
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
            WinitEvent::Input(event) => state.input(event),
            WinitEvent::Focus(focused) => state.host_focus(focused),
        }
    })?;

    let display = Display::<State>::new()?;
    let mut display_handle = display.handle();
    let mut seat_state = SeatState::new();
    let mut seat = seat_state.new_wl_seat(&display_handle, "seat0");
    let keyboard = seat.add_keyboard(Default::default(), 500, 25)?;
    let pointer = seat.add_pointer();
    let mut state = State {
        backend,
        compositor_state: CompositorState::new::<State>(&display_handle),
        shm_state: ShmState::new::<State>(&display_handle, []),
        xdg_shell_state: XdgShellState::new_with_capabilities::<State>(&display_handle, []),
        space: Space::default(),
        seat_state,
        keyboard,
        pointer,
        keys: Vec::new(),
        buttons: Vec::new(),
        pointer_position: None,
        scene_changed: false,
        pointer_target: None,
        host_focused: true,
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
            if state.scene_changed {
                state.scene_changed = false;
                state.refresh_pointer();
            }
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
