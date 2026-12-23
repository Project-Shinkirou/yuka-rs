// SPDX-License-Identifier: MIT OR Apache-2.0

use super::{audio::Mixer, game::Game};
use shinki_emu_abi as abi;
use shinki_emu_sdk::native::{NativeFailure as Failure, ServiceContext, lease_cpu};
use shinki_emu_sdk::{host_audio::HostAudioSink, runtime::AudioSink};
use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    ptr,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering},
        mpsc::{Receiver, RecvTimeoutError, SyncSender, TrySendError, sync_channel},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

pub(super) const INITIAL_CONTEXT: u64 = 1;
pub(super) const OUTPUT_EPOCH: u64 = 1; // The raster size is fixed for each session.
const QUEUE_CAPACITY: usize = 32;

pub(super) enum Command {
    Advance,
    Back,
    Move(i32),
    Click(f32, f32, abi::FrameIdentity),
    Choose(usize),
    Save,
    Load,
    SetPaused(bool),
    Wake,
}

struct Published {
    generation: u64,
    timestamp_ns: u64,
    pixels: Arc<Vec<u8>>,
}

struct Shared {
    services: ServiceContext,
    surface: abi::SurfaceInfo,
    published: Mutex<Option<Published>>,
    leases: Arc<AtomicUsize>,
    state: AtomicU32,
}

impl Shared {
    fn new(services: ServiceContext, surface: abi::SurfaceInfo) -> Self {
        Self {
            services,
            surface,
            published: Mutex::new(None),
            leases: Arc::new(AtomicUsize::new(0)),
            state: AtomicU32::new(abi::SESSION_RUNNING),
        }
    }

    fn frame(&self, previous: abi::FrameIdentity) -> Result<abi::FrameSurface, Failure> {
        if self.state.load(Ordering::Acquire) == abi::SESSION_FAILED {
            return Err(worker_failure());
        }
        if self.services.cancelled.load(Ordering::Acquire) {
            return Err(cancelled());
        }
        let mut output = abi::FrameSurface {
            state: abi::FRAME_PENDING,
            reserved: 0,
            identity: abi::FrameIdentity {
                session_epoch: self.services.session,
                output_epoch: OUTPUT_EPOCH,
                generation: 0,
            },
            timestamp_ns: 0,
            info: self.surface,
            cpu: abi::CpuLease {
                pixels: abi::Bytes::EMPTY,
                owner: ptr::null_mut(),
                release: None,
            },
        };
        if let Some(published) = self.published.lock().unwrap().as_ref() {
            output.identity.generation = published.generation;
            output.timestamp_ns = published.timestamp_ns;
            if output.identity == previous {
                output.state = abi::FRAME_UNCHANGED;
            } else {
                output.cpu = lease_cpu(&published.pixels, &self.leases, |pixels| pixels.as_slice())
                    .ok_or_else(|| {
                        Failure::new(abi::CAPACITY, "YUKA_LEASES", "return a CPU frame lease")
                    })?;
                output.state = abi::FRAME_READY;
            }
        }
        Ok(output)
    }
}

pub(super) struct Session {
    shared: Arc<Shared>,
    commands: SyncSender<Command>,
    #[cfg(not(target_arch = "wasm32"))]
    worker: JoinHandle<bool>,
    #[cfg(target_arch = "wasm32")]
    worker: std::cell::RefCell<(Driver, Receiver<Command>)>,
    sink: Arc<HostAudioSink>,
}

impl Session {
    pub(super) fn services(session: u64, cancellation: abi::CancellationService) -> ServiceContext {
        ServiceContext {
            session,
            epoch: AtomicU64::new(INITIAL_CONTEXT),
            cancelled: AtomicBool::new(false),
            waiting: AtomicBool::new(false),
            text: None,
            window: None,
            host_cancel: Some(cancellation),
        }
    }

    pub(super) fn start(
        services: ServiceContext,
        game: Game,
        surface: abi::SurfaceInfo,
        sink: Arc<HostAudioSink>,
    ) -> Result<Self, Failure> {
        let shared = Arc::new(Shared::new(services, surface));
        let (commands, receiver) = sync_channel(QUEUE_CAPACITY);
        let audio = sink.clone();
        #[cfg(target_arch = "wasm32")]
        let worker = std::cell::RefCell::new((
            Driver::new(game, audio).map_err(|_| worker_failure())?,
            receiver,
        ));
        #[cfg(not(target_arch = "wasm32"))]
        let worker = {
            let worker_shared = Arc::clone(&shared);
            let worker = thread::Builder::new()
                .name("yuka".into())
                .spawn(move || {
                    let completed = catch_unwind(AssertUnwindSafe(|| {
                        run(&worker_shared, receiver, game, audio)
                    }))
                    .is_ok_and(|r| r.is_ok());
                    worker_shared.services.invalidate();
                    worker_shared.state.store(
                        if completed {
                            abi::SESSION_FINISHED
                        } else {
                            abi::SESSION_FAILED
                        },
                        Ordering::Release,
                    );
                    completed
                })
                .map_err(|_| {
                    Failure::new(
                        abi::CORE_ERROR,
                        "YUKA_WORKER_START",
                        "could not start the Yuka worker",
                    )
                })?;
            worker
        };
        Ok(Self {
            shared,
            commands,
            worker,
            sink,
        })
    }

    pub(super) fn check_cancelled(&self) -> Result<(), Failure> {
        check_cancelled(&self.shared.services)
    }

    pub(super) fn enqueue(&self, command: Command) -> Result<(), Failure> {
        self.check_cancelled()?;
        self.commands
            .try_send(command)
            .map_err(|error| match error {
                TrySendError::Full(_) => {
                    Failure::new(abi::CAPACITY, "YUKA_QUEUE_FULL", "Yuka input queue is full")
                }
                TrySendError::Disconnected(_) => worker_failure(),
            })
    }

    pub(super) fn state(&self) -> abi::SessionState {
        let shared = &self.shared;
        let mut state = shared.state.load(Ordering::Acquire);
        let error = if state == abi::SESSION_FAILED {
            worker_failure().diagnostic()
        } else {
            if shared.services.cancelled.load(Ordering::Acquire) {
                state = abi::SESSION_FINISHED;
            }
            abi::Error::default()
        };
        abi::SessionState {
            state,
            flags: 0,
            context_epoch: shared.services.epoch.load(Ordering::Acquire),
            output_epoch: OUTPUT_EPOCH,
            error,
        }
    }

    pub(super) fn frame(&self, previous: abi::FrameIdentity) -> Result<abi::FrameSurface, Failure> {
        self.shared.frame(previous)
    }

    pub(super) fn cancel(&self) {
        self.shared.services.cancel();
        let _ = self.sink.cancel();
        // A full queue already wakes the worker; a disconnected queue needs no wakeup.
        let _ = self.commands.try_send(Command::Wake);
    }

    pub(super) fn stop(self) -> Result<(), Failure> {
        self.cancel();
        #[cfg(target_arch = "wasm32")]
        {
            self.shared.services.invalidate();
            self.worker
                .into_inner()
                .0
                .player
                .shutdown()
                .map_err(|_| worker_failure())?;
            Ok(())
        }
        #[cfg(not(target_arch = "wasm32"))]
        match self.worker.join() {
            Ok(true) => Ok(()),
            Ok(false) | Err(_) => Err(worker_failure()),
        }
    }
}

struct Driver {
    mixer: Mixer,
    player: crate::adapter::Player,
    generation: u64,
    paused: bool,
    dirty: bool,
}
impl Driver {
    fn new(game: Game, sink: Arc<HostAudioSink>) -> crate::Result<Self> {
        let player = game.start()?;
        Ok(Self {
            player,
            mixer: Mixer::new(sink),
            generation: 0,
            paused: false,
            dirty: true,
        })
    }
    fn step(
        &mut self,
        shared: &Shared,
        command: Result<Command, RecvTimeoutError>,
        now: u64,
    ) -> crate::Result<bool> {
        let Self {
            mixer,
            player,
            generation,
            paused,
            dirty,
        } = self;
        player.menu.name_input = shared.services.window.is_some();
        mixer.pump(player)?;
        if mixer.resumed {
            *dirty = true;
            mixer.resumed = false;
        }
        if mixer.frame.is_some() || (*dirty && player.runtime.movie_request().is_none()) {
            *generation = generation.checked_add(1).expect("yuka generation overflow");
            let next = Published {
                generation: *generation,
                timestamp_ns: now,
                pixels: Arc::new(if let Some(pixels) = mixer.frame.take() {
                    pixels
                } else {
                    player
                        .frame()?
                        .iter()
                        .flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8, 255])
                        .collect()
                }),
            };
            *shared.published.lock().unwrap() = Some(next);
            *dirty = false;
        }
        match command {
            Ok(Command::Advance | Command::Back | Command::Click(..))
                if !*paused && player.runtime.movie_request().is_some() =>
            {
                mixer.skip(player)?;
                *dirty = true;
            }
            Ok(Command::Choose(_) | Command::Save | Command::Load)
                if player.runtime.movie_request().is_some() => {}
            Ok(Command::Back) if !*paused => {
                player.menu.back(&mut player.runtime)?;
                *dirty = true;
            }
            Ok(action)
                if !*paused
                    && !player.menu.playing()
                    && !matches!(action, Command::SetPaused(_)) =>
            {
                let (point, index, delta) = match action {
                    Command::Click(x, y, id)
                        if id.session_epoch == shared.services.session
                            && id.output_epoch == OUTPUT_EPOCH
                            && id.generation == *generation =>
                    {
                        (Some((x, y)), None, 0)
                    }
                    Command::Choose(i) => (None, Some(i), 0),
                    Command::Advance => (None, None, 0),
                    Command::Move(n) => (None, None, n),
                    _ => return Ok(true),
                };
                let ld_start = player.menu.ld_name(point, index, delta);
                let mut confirmed = false;
                if ld_start || player.menu.name_hit(point) {
                    let mut name = player.runtime.player_name();
                    if let Some(family) = prompt_name(&shared.services, "姓", &name.family)
                        && let Some(given) = prompt_name(&shared.services, "名", &name.given)
                    {
                        name.family = family;
                        name.given = given;
                        if player.runtime.set_player_name(name).is_ok() {
                            confirmed = true;
                            player.runtime.flush_native_globals()?;
                        }
                    }
                    *dirty = true;
                    if !ld_start || !confirmed {
                        return Ok(true);
                    }
                }
                if player
                    .menu
                    .activate(&mut player.runtime, &player.saves, point, index, delta)?
                {
                    return Ok(false);
                }
                *dirty = true;
            }
            Ok(Command::Click(x, y, id))
                if !*paused
                    && id.session_epoch == shared.services.session
                    && id.output_epoch == OUTPUT_EPOCH
                    && id.generation == *generation =>
            {
                let count = player.runtime.choices().len();
                if count == 0 {
                    player.runtime.advance()?;
                    *dirty = true;
                } else if let Some(i) = crate::desktop::menu_hit(Some((x, y)), count) {
                    player.runtime.choose(i)?;
                    *dirty = true;
                }
            }
            Ok(Command::Advance) if !*paused && player.runtime.choices().is_empty() => {
                player.runtime.advance()?;
                *dirty = true;
            }
            Ok(Command::Choose(i)) if !*paused && i < player.runtime.choices().len() => {
                player.runtime.choose(i)?;
                *dirty = true;
            }
            Ok(Command::Save) if !*paused && player.runtime.can_save() => player.save(999)?,
            Ok(Command::Load)
                if !*paused && crate::desktop::quick_name(&player.saves).is_some() =>
            {
                player.load(if player.has_save(999) { 999 } else { 99 })?;
                *dirty = true;
            }
            Ok(Command::SetPaused(value)) => {
                *paused = value;
                player.menu.pause_host(&mut player.runtime, value);
                shared.state.store(
                    if *paused {
                        abi::SESSION_PAUSED
                    } else {
                        abi::SESSION_RUNNING
                    },
                    Ordering::Release,
                );
            }
            Ok(_) | Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Ok(false),
        }
        if !*paused {
            *dirty |= player.runtime.tick()?;
            if player.menu.playing() && player.runtime.scene.finished {
                player.menu.title(&mut player.runtime)?;
                *dirty = true;
            }
        }

        Ok(true)
    }
}
#[cfg(not(target_arch = "wasm32"))]
fn run(
    shared: &Shared,
    commands: Receiver<Command>,
    game: Game,
    sink: Arc<HostAudioSink>,
) -> crate::Result<()> {
    let mut driver = Driver::new(game, sink)?;
    let start = Instant::now();
    while !shared.services.is_cancelled() {
        let cmd = commands.recv_timeout(Duration::from_millis(16));
        if !driver.step(shared, cmd, start.elapsed().as_nanos() as u64)? {
            break;
        }
    }
    driver.player.shutdown()?;
    Ok(())
}
#[cfg(target_arch = "wasm32")]
impl Session {
    pub(super) fn advance(&self, now: u64) -> Result<abi::FrameIdentity, Failure> {
        self.check_cancelled()?;
        let mut worker = self.worker.try_borrow_mut().map_err(|_| worker_failure())?;
        let (driver, rx) = &mut *worker;
        let command = rx.try_recv().map_err(|_| RecvTimeoutError::Timeout);
        if !driver
            .step(&self.shared, command, now)
            .map_err(|_| worker_failure())?
        {
            self.shared
                .state
                .store(abi::SESSION_FINISHED, Ordering::Release);
        }
        Ok(abi::FrameIdentity {
            session_epoch: self.shared.services.session,
            output_epoch: OUTPUT_EPOCH,
            generation: driver.generation,
        })
    }
}
pub(super) fn check_cancelled(services: &ServiceContext) -> Result<(), Failure> {
    if services.is_cancelled() {
        return Err(cancelled());
    }
    Ok(())
}

fn cancelled() -> Failure {
    Failure::new(abi::CANCELLED, "YUKA_CANCELLED", "Yuka session cancelled")
}

fn worker_failure() -> Failure {
    Failure::new(abi::PANICKED, "YUKA_WORKER", "Yuka worker failed")
}

fn prompt_name(services: &ServiceContext, label: &str, initial: &str) -> Option<String> {
    static REQUEST: AtomicU64 = AtomicU64::new(1);
    let service = services.window?;
    let request = service.request?;
    if services.is_cancelled() {
        return None;
    }
    let buttons = [
        abi::WindowButton {
            id: 1,
            reserved: 0,
            label: abi::Bytes::new("确定".as_bytes()),
        },
        abi::WindowButton {
            id: 2,
            reserved: 0,
            label: abi::Bytes::new("取消".as_bytes()),
        },
    ];
    // Only zero-valued scalar fields, null pointers and empty byte spans are omitted.
    let args = abi::WindowRequest {
        session_epoch: services.session,
        context_epoch: services.epoch.load(Ordering::Acquire),
        request_id: REQUEST.fetch_add(1, Ordering::Relaxed),
        kind: abi::WINDOW_MODAL,
        flags: abi::MODAL_TEXT_INPUT,
        text: abi::Bytes::new(label.as_bytes()),
        caption: abi::Bytes::new("姓名".as_bytes()),
        initial_text: abi::Bytes::new(initial.as_bytes()),
        buttons: buttons.as_ptr(),
        button_count: buttons.len(),
        ..unsafe { std::mem::zeroed() }
    };
    let mut storage = vec![0; abi::MAX_MODAL_TEXT];
    let mut output = abi::WindowResult {
        input: abi::TextBuffer {
            data: storage.as_mut_ptr(),
            capacity: storage.len(),
            len: 0,
        },
        ..unsafe { std::mem::zeroed() }
    };
    let mut error = abi::Error::default();
    // Host owns the service until close joins our worker. All spans outlive this synchronous call.
    if unsafe { request(service.context, &args, &mut output, &mut error) } != abi::OK
        || output.valid_fields & abi::WINDOW_RESULT_MODAL == 0
        || output.selected_button != 1
    {
        return None;
    }
    std::str::from_utf8(storage.get(..output.input.len)?)
        .ok()
        .map(str::to_owned)
}
