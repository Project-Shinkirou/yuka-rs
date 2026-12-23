// SPDX-License-Identifier: MIT OR Apache-2.0

//! Yuka native ABI, adapted from ShinkiEMU example cac51535.
#![deny(unsafe_op_in_unsafe_fn)]

mod audio;
mod game;
mod movie;
mod session;

use game::Game;
use session::{Command, Session};
use shinki_emu_abi as abi;
use shinki_emu_sdk::native::NativeFailure as Failure;
use std::{
    cell::RefCell,
    ffi::c_void,
    io,
    panic::{AssertUnwindSafe, catch_unwind},
    path::Path,
    ptr,
};

const FORMAT: abi::Bytes = abi::Bytes::from_static(b"yuka.yks001");
const PLUGIN_ID: abi::Bytes = abi::Bytes::from_static(b"yuka-rs");
const PATH_LIMIT: usize = 32_768;
const INPUT_LIMIT: usize = 256;

static API: abi::CoreApi = abi::CoreApi {
    header: abi::Header::of::<abi::CoreApi>(),
    layout: abi::CORE_LAYOUT,
    describe: Some(describe),
    open: Some(open),
    input: Some(input),
    state: Some(state),
    cancel: Some(cancel),
    close: Some(close),
    extension: Some(extension),
};

/// Query entry for a statically linked host.
///
/// # Safety
/// A non-null `output` must be writable for one table pointer.
pub unsafe extern "C" fn yuka_query(version: u32, output: *mut *const abi::CoreApi) -> abi::Status {
    if output.is_null() {
        return abi::INVALID_ARGUMENT;
    }
    unsafe { output.write(ptr::null()) };
    if version != abi::ABI_VERSION {
        return abi::UNSUPPORTED;
    }
    unsafe { output.write(&API) };
    abi::OK
}

/// Query entry for a dynamically loaded core package.
///
/// # Safety
/// A non-null `output` must be writable for one table pointer.

#[unsafe(no_mangle)]
pub unsafe extern "C" fn shinki_emu_query(
    version: u32,
    output: *mut *const abi::CoreApi,
) -> abi::Status {
    unsafe { yuka_query(version, output) }
}

fn invalid(status: abi::Status) -> Failure {
    Failure::new(status, "YUKA_REQUEST", "invalid Yuka ABI request")
}

fn boundary(error: *mut abi::Error, run: impl FnOnce() -> Result<(), Failure>) -> abi::Status {
    let result = catch_unwind(AssertUnwindSafe(run)).unwrap_or_else(|_| {
        Err(Failure::new(
            abi::PANICKED,
            "YUKA_PANICKED",
            "Yuka callback panicked",
        ))
    });
    let (status, diagnostic) = match result {
        Ok(()) => (abi::OK, abi::Error::default()),
        Err(cause) if cause.status == abi::NO_MATCH => (abi::NO_MATCH, abi::Error::default()),
        Err(cause) => (cause.status, cause.diagnostic()),
    };
    if !error.is_null() {
        unsafe { error.write(diagnostic) };
    }
    status
}

unsafe extern "C" fn initialize(
    diagnostics: *const abi::Diagnostics,
    error: *mut abi::Error,
) -> abi::Status {
    boundary(error, || {
        let sink = unsafe { diagnostics.as_ref() }.ok_or_else(|| invalid(abi::INVALID_ARGUMENT))?;
        if !sink.header.accepts::<abi::Diagnostics>() || sink.emit.is_none() || sink.flush.is_none()
        {
            return Err(invalid(abi::INVALID_ARGUMENT));
        }
        // Yuka emits no logs; errors are returned directly to the caller.
        Ok(())
    })
}

unsafe extern "C" fn describe(output: *mut abi::Descriptor, error: *mut abi::Error) -> abi::Status {
    boundary(error, || {
        if output.is_null() {
            return Err(invalid(abi::INVALID_ARGUMENT));
        }
        unsafe {
            output.write(abi::Descriptor {
                header: abi::Header::of::<abi::Descriptor>(),
                family_id: abi::Bytes::from_static(b"yuka-system"),
                plugin_id: PLUGIN_ID,
                version: abi::Bytes::from_static(env!("CARGO_PKG_VERSION").as_bytes()),
                behavior: Some(abi::behaviors!(abi::CAP_CPU_SURFACE => 1)),
                formats: &FORMAT,
                format_count: 1,
                configuration: ptr::null(),
                configuration_count: 0,
                display_name: abi::Bytes::from_static(b"Yuka RS"),
                family_name: abi::Bytes::from_static(b"Yuka"),
                render: abi::RenderExtentSupport::default(),
            });
        }
        Ok(())
    })
}

fn load_game(path: &Path) -> Result<Game, Failure> {
    if path.as_os_str().is_empty() {
        return Err(invalid(abi::INVALID_ARGUMENT));
    }
    match Game::load(path) {
        Ok(Some(game)) => Ok(game),
        Ok(None) => Err(Failure::new(abi::NO_MATCH, "", "")),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            Err(Failure::new(abi::NO_MATCH, "", ""))
        }
        Err(_) => Err(Failure::new(
            abi::CORE_ERROR,
            "YUKA_RESOURCE_IO",
            "could not read Yuka resource",
        )),
    }
}

thread_local! {
    static GAME_ID: RefCell<String> = const { RefCell::new(String::new()) };
}

unsafe extern "C" fn probe(
    path: abi::Bytes,
    output: *mut abi::ProbeResult,
    error: *mut abi::Error,
) -> abi::Status {
    boundary(error, || {
        if output.is_null() {
            return Err(invalid(abi::INVALID_ARGUMENT));
        }
        let path = Path::new(unsafe { path.text(PATH_LIMIT) }.map_err(invalid)?);
        let game = load_game(path)?;
        // The host copies this borrowed ID before calling the module again.
        let game_id = GAME_ID.with(|storage| {
            let mut id = storage.borrow_mut();
            *id = game.game_id(path);
            abi::Bytes::new(id.as_bytes())
        });
        unsafe {
            output.write(abi::ProbeResult {
                game_id,
                format: FORMAT,
                confidence_permyriad: 10_000,
                reserved: 0,
            });
        }
        Ok(())
    })
}

unsafe extern "C" fn open(
    request: *const abi::OpenRequest,
    output: *mut abi::OpenResult,
    error: *mut abi::Error,
) -> abi::Status {
    boundary(error, || {
        if output.is_null() {
            return Err(invalid(abi::INVALID_ARGUMENT));
        }
        // Leave no owned handle on any failed open, even without a successful result.
        unsafe { (&raw mut (*output).session).write(ptr::null_mut()) };
        let request = unsafe { request.as_ref() }.ok_or_else(|| invalid(abi::INVALID_ARGUMENT))?;
        if !request.header.accepts::<abi::OpenRequest>()
            || !request.host.header.accepts::<abi::HostServices>()
            || request.host.cancellation.is_cancelled.is_none()
            || request.session_epoch == 0
            || request.configuration_count != 0
            || request.render_extent != abi::Extent::default()
        {
            return Err(invalid(abi::INVALID_ARGUMENT));
        }
        let path = Path::new(unsafe { request.game_path.text(PATH_LIMIT) }.map_err(invalid)?);
        let mut services = Session::services(request.session_epoch, request.host.cancellation);
        if request.host.window.request.is_some() && request.host.window.invalidate.is_some() {
            services.window = Some(request.host.window);
        }
        session::check_cancelled(&services)?;
        let game = load_game(path)?;
        session::check_cancelled(&services)?;
        let mut game = game;
        #[cfg(target_arch = "wasm32")]
        {
            game.storage = "/user".into();
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let dirs =
                unsafe { request.service::<abi::HostDirectoriesV1>(abi::DIRECTORIES_SERVICE, 1) }
                    .map_err(invalid)?
                    .ok_or_else(|| invalid(abi::UNSUPPORTED))?;

            game.storage =
                Path::new(unsafe { (*dirs).data_directory.text(PATH_LIMIT) }.map_err(invalid)?)
                    .to_owned();
        }
        if !game.storage.is_absolute() {
            return Err(invalid(abi::INVALID_ARGUMENT));
        }
        let surface = game.surface();
        let sink = unsafe { shinki_emu_sdk::host_audio::HostAudioSink::from_request(request) }
            .map_err(invalid)?
            .ok_or_else(|| invalid(abi::UNSUPPORTED))?;
        let session = Session::start(services, game, surface, std::sync::Arc::new(sink))?;
        if let Err(cause) = session.check_cancelled() {
            session.stop()?;
            return Err(cause);
        }
        unsafe {
            output.write(abi::OpenResult {
                session: Box::into_raw(Box::new(session)).cast(),
                context_epoch: session::INITIAL_CONTEXT,
                output_epoch: session::OUTPUT_EPOCH,
                surface,
            });
        }
        Ok(())
    })
}

/// The host serializes ordinary callbacks, and close waits for cancel to finish.
unsafe fn session_ref<'a>(handle: abi::Session) -> Result<&'a Session, Failure> {
    unsafe { handle.cast::<Session>().as_ref() }.ok_or_else(|| invalid(abi::INVALID_ARGUMENT))
}

unsafe extern "C" fn input(
    handle: abi::Session,
    events: *const abi::InputEvent,
    count: usize,
    error: *mut abi::Error,
) -> abi::Status {
    boundary(error, || {
        let session = unsafe { session_ref(handle) }?;
        let events = unsafe { abi::borrowed_array(events, count, INPUT_LIMIT) }.map_err(invalid)?;
        for event in events {
            if event.pressed != 1 || event.repeat != 0 {
                continue;
            }
            let key = match event.kind {
                abi::INPUT_POINTER_BUTTON if event.button == abi::BUTTON_SECONDARY => "Escape",
                abi::INPUT_KEY => unsafe { event.physical_key.text(64) }.map_err(invalid)?,
                abi::INPUT_POINTER_BUTTON
                    if event.button == abi::BUTTON_PRIMARY
                        && (0.0..800.0).contains(&event.x)
                        && (0.0..600.0).contains(&event.y) =>
                {
                    session.enqueue(Command::Click(
                        event.x as f32,
                        event.y as f32,
                        event.displayed,
                    ))?;
                    continue;
                }
                _ => continue,
            };
            let command = match key {
                "Enter" | "Space" => Command::Advance,
                "Escape" => Command::Back,
                "ArrowUp" | "ArrowLeft" => Command::Move(-1),
                "ArrowDown" | "ArrowRight" => Command::Move(1),
                "F5" => Command::Save,
                "F9" => Command::Load,
                digit if digit.starts_with("Digit") => match digit[5..].parse::<usize>() {
                    Ok(n @ 1..=9) => Command::Choose(n - 1),
                    _ => continue,
                },
                _ => continue,
            };
            session.enqueue(command)?;
        }
        Ok(())
    })
}

unsafe extern "C" fn control(_: abi::Session, _: u32, _: *mut abi::Error) -> abi::Status {
    abi::UNSUPPORTED
}

unsafe extern "C" fn set_paused(
    handle: abi::Session,
    paused: u32,
    error: *mut abi::Error,
) -> abi::Status {
    boundary(error, || {
        if paused > 1 {
            return Err(invalid(abi::INVALID_ARGUMENT));
        }
        unsafe { session_ref(handle) }?.enqueue(Command::SetPaused(paused != 0))
    })
}

static PAUSE: abi::SessionPauseV1 = abi::SessionPauseV1 {
    header: abi::SessionPauseV1::HEADER,
    set_paused: Some(set_paused),
};

unsafe extern "C" fn state(
    handle: abi::Session,
    output: *mut abi::SessionState,
    error: *mut abi::Error,
) -> abi::Status {
    boundary(error, || {
        let session = unsafe { session_ref(handle) }?;
        if output.is_null() {
            return Err(invalid(abi::INVALID_ARGUMENT));
        }
        unsafe { output.write(session.state()) };
        Ok(())
    })
}

unsafe extern "C" fn frame(
    handle: abi::Session,
    previous: abi::FrameIdentity,
    output: *mut abi::FrameSurface,
    error: *mut abi::Error,
) -> abi::Status {
    boundary(error, || {
        let session = unsafe { session_ref(handle) }?;
        if output.is_null() {
            return Err(invalid(abi::INVALID_ARGUMENT));
        }
        unsafe { output.write(session.frame(previous)?) };
        Ok(())
    })
}

unsafe extern "C" fn cancel(handle: abi::Session) {
    if let Some(session) = unsafe { handle.cast::<Session>().as_ref() } {
        session.cancel();
    }
}

unsafe extern "C" fn close(handle: abi::Session, error: *mut abi::Error) -> abi::Status {
    boundary(error, || {
        if handle.is_null() {
            return Err(invalid(abi::INVALID_ARGUMENT));
        }
        unsafe { Box::from_raw(handle.cast::<Session>()) }.stop()
    })
}

unsafe extern "C" fn extension(
    name: abi::Bytes,
    version: u32,
    output: *mut *const std::ffi::c_void,
) -> abi::Status {
    unsafe { abi::extensions_v1(resolve_v1, name, version, output) }
}

unsafe extern "C" fn resolve_v1(
    name: abi::Bytes,
    version: u32,
    output: *mut *const c_void,
) -> abi::Status {
    if output.is_null() {
        return abi::INVALID_ARGUMENT;
    }
    unsafe { output.write(ptr::null()) };
    if version == abi::AUDIO_OUTPUT_VERSION
        && unsafe { name.as_slice(128) } == Ok(abi::AUDIO_OUTPUT_EXTENSION)
    {
        unsafe { output.write(ptr::from_ref(&abi::AUDIO_OUTPUT_MARKER).cast()) };
        return abi::OK;
    }
    #[cfg(target_arch = "wasm32")]
    if version == 1 && unsafe { name.as_slice(128) } == Ok(abi::COOPERATIVE_PUMP_EXTENSION) {
        static PUMP: abi::CooperativePumpV1 = abi::CooperativePumpV1 {
            header: abi::CooperativePumpV1::HEADER,
            advance: Some(advance),
        };
        unsafe { output.write(ptr::from_ref(&PUMP).cast()) };
        return abi::OK;
    }
    const STANDARD: abi::StandardExtensions =
        abi::standard_extensions!(Some(initialize), Some(probe), Some(control), Some(frame));
    if let Some(table) =
        STANDARD.resolve(unsafe { name.as_slice(128) }.unwrap_or_default(), version)
    {
        unsafe { output.write(table) };
        return abi::OK;
    }
    if version == abi::SESSION_PAUSE_VERSION
        && unsafe { name.as_slice(128) } == Ok(abi::SESSION_PAUSE_EXTENSION)
    {
        unsafe { output.write(ptr::from_ref(&PAUSE).cast()) };
        return abi::OK;
    }
    abi::UNSUPPORTED
}

#[test]
fn pause_extension_is_versioned_and_rejects_invalid_flags() {
    let mut table = ptr::null();
    let name = abi::Bytes::new(abi::SESSION_PAUSE_EXTENSION);
    unsafe {
        assert_eq!(extension(name, 1, &mut table), abi::OK);
        let pause = &*table.cast::<abi::SessionPauseV1>();
        assert_eq!(pause.header.version, 1);
        let mut error = abi::Error::default();
        assert_eq!(
            pause.set_paused.unwrap()(ptr::null_mut(), 2, &mut error),
            abi::INVALID_ARGUMENT
        );
        assert_eq!(extension(name, 2, &mut table), abi::INCOMPATIBLE);
        assert!(table.is_null());
    }
}

#[cfg(target_arch = "wasm32")]
unsafe extern "C" fn advance(
    handle: abi::Session,
    now: u64,
    out: *mut abi::FrameIdentity,
    error: *mut abi::Error,
) -> abi::Status {
    boundary(error, || {
        if out.is_null() {
            return Err(invalid(abi::INVALID_ARGUMENT));
        }
        let id = unsafe { session_ref(handle) }?.advance(now)?;
        unsafe { out.write(id) };
        Ok(())
    })
}
