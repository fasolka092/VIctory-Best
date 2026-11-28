//! `XboxBvhBuilder.dll`: the console's ray-tracing structure builder (the
//! title ships it; Xbox's D3D12 ray tracing runs on it). Its API is a C++
//! class whose methods take D3D12's own ray-tracing descriptions:
//!
//! - `BuildRaytracingAccelerationStructure(ID3D12GraphicsCommandList4*,
//!   const D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_DESC*, UINT,
//!   const D3D12_RAYTRACING_ACCELERATION_STRUCTURE_POSTBUILD_INFO_DESC*)`:
//!   DXR's own call, as a method;
//! - `BuildRaytracingAccelerationStructureBatched2X`, the console's batched
//!   form (`D3D12XBOX_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_BATCHED_DESC2`,
//!   layout not known here);
//! - `CopyRaytracingAccelerationStructure`, `GetRaytracingAccelerationStructurePrebuildInfo`;
//! - `Rehydrate...X`: structures the title ships pre-built and packed
//!   ("dehydrated"), unpacked in place.
//!
//! So the title says what geometry each structure holds (vertex and index
//! buffers, formats, counts, the instances of a top level) in the form the
//! host's own ray tracing (DXR) takes. `VICTORY_BVH_CALLS=1` (off by
//! default) binds the title's imports of these methods to the functions
//! here, which count and describe the calls in the log and call the
//! title's own DLL: nothing changes but the log. It is the first step of a
//! hardware ray-tracing path (docs/dxr-plan.md).
//!
//! The description layouts are D3D12's public API (d3d12.h): what the log
//! reads of them is checked to make sense (a type of 0 or 1) before more is
//! read.

use std::collections::BTreeMap;
use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use victory_loader::{ImportResolver, Provenance, Resolution};
use victory_pe::ImportSymbol;

/// The DLL the title imports the builder from.
pub const BUILDER_DLL: &str = "XboxBvhBuilder.dll";

/// Whether the builder's calls are described (`VICTORY_BVH_CALLS=1`).
pub fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_BVH_CALLS").is_some_and(|v| v == "1"))
}

/// The methods described, by their exported (decorated) names.
const NAMES: [&str; 6] = [
    "?BuildRaytracingAccelerationStructure@XboxBvhBuilder@@QEAAXPEAUID3D12GraphicsCommandList4@@PEBUD3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_DESC@@IPEBUD3D12_RAYTRACING_ACCELERATION_STRUCTURE_POSTBUILD_INFO_DESC@@@Z",
    "?BuildRaytracingAccelerationStructureBatched2X@XboxBvhBuilder@@QEAAXPEAUID3D12GraphicsCommandList6@@IPEBUD3D12XBOX_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_BATCHED_DESC2@@@Z",
    "?CopyRaytracingAccelerationStructure@XboxBvhBuilder@@QEAAXPEAUID3D12GraphicsCommandList4@@_K1W4D3D12_RAYTRACING_ACCELERATION_STRUCTURE_COPY_MODE@@@Z",
    "?RehydrateRaytracingAccelerationStructureBatched2X@XboxBvhBuilder@@QEAAJPEAUID3D12GraphicsCommandList8@@IPEBUD3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_DESC@@PEB_K@Z",
    "?RehydrateRaytracingAccelerationStructureBatchedX@XboxBvhBuilder@@QEAAJPEAUID3D12GraphicsCommandList8@@IPEBUD3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_DESC@@@Z",
    "?GetRaytracingAccelerationStructurePrebuildInfo@XboxBvhBuilder@@QEAAXPEBUD3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_INPUTS@@PEBUD3D12XBOX_XDXR_STREAM_DESC@@PEAUD3D12_RAYTRACING_ACCELERATION_STRUCTURE_PREBUILD_INFO@@@Z",
];

static ORIGINALS: [AtomicUsize; 6] = [const { AtomicUsize::new(0) }; 6];

/// Binds the title's imports of [`BUILDER_DLL`]'s methods to the functions
/// here when [`on`]; everything else as `inner` binds it.
pub struct Interpose<'a> {
    pub inner: &'a dyn ImportResolver,
}

impl ImportResolver for Interpose<'_> {
    fn resolve(&self, dll: &str, symbol: &ImportSymbol) -> Resolution {
        let found = self.inner.resolve(dll, symbol);
        if !on() || !dll.eq_ignore_ascii_case(BUILDER_DLL) {
            return found;
        }
        match (&found, symbol) {
            (&Resolution::Found { address, .. }, ImportSymbol::Name { name, .. }) => match interpose(name, address) {
                Some(ours) => Resolution::Found { address: ours, provenance: Provenance::Hle },
                None => found,
            },
            _ => found,
        }
    }
}

fn interpose(name: &str, original: usize) -> Option<usize> {
    let i = NAMES.iter().position(|n| *n == name)?;
    ORIGINALS[i].store(original, Relaxed);
    let ours = [
        build as *const () as usize,
        build_batched2 as *const () as usize,
        copy as *const () as usize,
        rehydrate_batched2 as *const () as usize,
        rehydrate_batched as *const () as usize,
        prebuild_info as *const () as usize,
    ][i];
    tracing::info!(name = name.split('@').next().unwrap_or(name), "ray-tracing builder: the title's call goes through ours (VICTORY_BVH_CALLS)");
    Some(ours)
}

fn original(i: usize) -> usize {
    ORIGINALS[i].load(Relaxed)
}

// The layouts read (d3d12.h, x64).
/// `D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_DESC`: destination (u64),
/// the inputs (24 bytes from byte 8: type, flags, count, layout, the
/// descriptions' address), source, scratch.
const BUILD_DESC_BYTES: usize = 48;
const INPUTS_AT: usize = 8;
const SOURCE_AT: usize = 32;
/// An item of the console's batched form
/// (`D3D12XBOX_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_BATCHED_DESC2`), as the
/// title's calls show it (2026-11-27, plausible build descriptions found
/// every 80 bytes): a build description (48 bytes), u32 the post-build
/// descriptions' count (1 seen), u32 0, u64 their address, 16 bytes of 0.
const BATCHED2_ITEM_BYTES: usize = 80;
/// `D3D12_RAYTRACING_GEOMETRY_DESC`: type, flags, then the triangles'
/// description: transform (u64), index format, vertex format, index count,
/// vertex count, index buffer (u64), vertex buffer (u64) and stride (u64).
const GEOMETRY_DESC_BYTES: usize = 56;

const TOP_LEVEL: u32 = 0;
const BOTTOM_LEVEL: u32 = 1;
const PERFORM_UPDATE: u32 = 0x20;
const ARRAY_OF_POINTERS: u32 = 1;

/// Counts since the last line in the log.
#[derive(Default)]
struct Tally {
    top: u64,
    bottom: u64,
    updates: u64,
    instances: u64,
    geometries: u64,
    triangles: u64,
    aabb_geometries: u64,
    odd: u64,
    batched2: u64,
    batched2_items: u64,
    rehydrated: u64,
    rehydrate_calls: u64,
    copies: BTreeMap<u32, u64>,
    prebuild: u64,
    /// (vertex format, index format) → geometries.
    formats: BTreeMap<(u32, u32), u64>,
    /// Vertex strides seen → geometries.
    strides: BTreeMap<u64, u64>,
    /// Flags of the builds → builds.
    flags: BTreeMap<u32, u64>,
}

impl Tally {
    fn add(&mut self, o: &Tally) {
        self.top += o.top;
        self.bottom += o.bottom;
        self.updates += o.updates;
        self.instances += o.instances;
        self.geometries += o.geometries;
        self.triangles += o.triangles;
        self.aabb_geometries += o.aabb_geometries;
        self.odd += o.odd;
        for (k, v) in &o.formats {
            *self.formats.entry(*k).or_default() += v;
        }
        for (k, v) in &o.strides {
            *self.strides.entry(*k).or_default() += v;
        }
        for (k, v) in &o.flags {
            *self.flags.entry(*k).or_default() += v;
        }
    }
}

static TALLY: Mutex<Option<Tally>> = Mutex::new(None);
static LAST_LINE_MS: AtomicU64 = AtomicU64::new(0);
/// The first calls are described one by one.
static DESCRIBED: AtomicU64 = AtomicU64::new(0);
const DESCRIBE_FIRST: u64 = 24;

fn now_ms() -> u64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64
}

fn with_tally(f: impl FnOnce(&mut Tally)) {
    let mut t = TALLY.lock().unwrap_or_else(|e| e.into_inner());
    f(t.get_or_insert_with(Tally::default));
    let now = now_ms();
    let last = LAST_LINE_MS.load(Relaxed);
    if now >= last + 5000
        && LAST_LINE_MS.compare_exchange(last, now, Relaxed, Relaxed).is_ok()
        && let Some(t) = t.take()
    {
        log_tally(&t, now - last);
    }
}

fn log_tally(t: &Tally, ms: u64) {
    let secs = (ms as f64 / 1000.0).max(0.001);
    tracing::info!(
        "ray-tracing builder in {secs:.1} s: builds {} top level ({} instances), {} bottom level ({} geometries, {} triangles, {} of boxes), \
         {} updates, {} of a layout not read; batched (console form) {} calls of {} items; rehydrated {} in {} calls; copies {:?} (mode: count); \
         prebuild asked {}; build flags {:?}; formats (vertex, index) {:?}; vertex strides {:?}",
        t.top,
        t.instances,
        t.bottom,
        t.geometries,
        t.triangles,
        t.aabb_geometries,
        t.updates,
        t.odd,
        t.batched2,
        t.batched2_items,
        t.rehydrated,
        t.rehydrate_calls,
        t.copies,
        t.prebuild,
        t.flags,
        t.formats,
        t.strides,
    );
}

/// Reads a `T` at `at + offset` (title memory the title handed us).
///
/// # Safety
/// `at + offset` must be readable for `size_of::<T>()` bytes.
unsafe fn read<T: Copy>(at: *const u8, offset: usize) -> T {
    // SAFETY: the caller's contract.
    unsafe { at.add(offset).cast::<T>().read_unaligned() }
}

/// Whether `[at, at + len)` is committed, readable memory (no guard page):
/// what the title hands us is read only then, so a layout read wrongly
/// cannot fault (a misread count once sent a read past a stack's end).
fn readable(at: usize, len: usize) -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEMORY_BASIC_INFORMATION, VirtualQuery};
        const READABLE: u32 = 0x02 | 0x04 | 0x08 | 0x20 | 0x40 | 0x80;
        const GUARD_OR_NONE: u32 = 0x100 | 0x01;
        if at == 0 || len == 0 {
            return false;
        }
        let Some(end) = at.checked_add(len) else { return false };
        let mut p = at;
        while p < end {
            let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
            // SAFETY: a query of our own address space into a local.
            let n = unsafe { VirtualQuery(p as *const c_void, &mut info, size_of_val(&info)) };
            if n == 0
                || info.State != MEM_COMMIT
                || info.Protect & READABLE == 0
                || info.Protect & GUARD_OR_NONE != 0
            {
                return false;
            }
            let region_end = info.BaseAddress as usize + info.RegionSize;
            if region_end <= p {
                return false;
            }
            p = region_end;
        }
        true
    }
    #[cfg(not(windows))]
    {
        let _ = (at, len);
        false
    }
}

/// A build description's head, read when readable and plausible: a
/// destination aligned as structures are (256 bytes), a type of 0 or 1, the
/// flags D3D12 has, an array or array of pointers, a sane count.
#[derive(Clone, Copy)]
struct Head {
    dest: u64,
    kind: u32,
    flags: u32,
    count: u32,
    layout: u32,
    descs: u64,
    source: u64,
}

fn head_at(desc: *const u8) -> Option<Head> {
    if !readable(desc as usize, BUILD_DESC_BYTES) {
        return None;
    }
    // SAFETY: readable for a build description's bytes (checked above).
    let h = unsafe {
        Head {
            dest: read::<u64>(desc, 0),
            kind: read::<u32>(desc, INPUTS_AT),
            flags: read::<u32>(desc, INPUTS_AT + 4),
            count: read::<u32>(desc, INPUTS_AT + 8),
            layout: read::<u32>(desc, INPUTS_AT + 12),
            descs: read::<u64>(desc, INPUTS_AT + 16),
            source: read::<u64>(desc, SOURCE_AT),
        }
    };
    let sane = h.dest != 0
        && h.dest < 1 << 44
        && h.dest % 256 == 0
        && (h.kind == TOP_LEVEL || h.kind == BOTTOM_LEVEL)
        && h.flags <= 0x3f
        && h.layout <= ARRAY_OF_POINTERS
        && h.count <= if h.kind == TOP_LEVEL { 1 << 20 } else { 4096 }
        && (h.count == 0 || h.descs != 0);
    sane.then_some(h)
}

/// Counts one build description (`desc` points at a
/// `D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_DESC`) when `count_it`,
/// and describes the first ones in the log. Returns whether it was one
/// (readable and plausible); nothing is read that is not readable.
fn tally_build(desc: *const u8, how: &str, count_it: bool) -> bool {
    let Some(h) = head_at(desc) else { return false };
    let mut detail = String::new();
    let mut scratch = Tally::default();
    let t = &mut scratch;
    *t.flags.entry(h.flags).or_default() += 1;
    if h.flags & PERFORM_UPDATE != 0 {
        t.updates += 1;
    }
    if h.kind == TOP_LEVEL {
        t.top += 1;
        t.instances += u64::from(h.count);
    } else {
        t.bottom += 1;
        let descs = h.descs as usize;
        for g in 0..h.count as usize {
            let geometry = if h.layout == ARRAY_OF_POINTERS {
                if !readable(descs + 8 * g, 8) {
                    break;
                }
                // SAFETY: readable (checked above).
                unsafe { read::<usize>(descs as *const u8, 8 * g) }
            } else {
                descs + GEOMETRY_DESC_BYTES * g
            };
            if !readable(geometry, GEOMETRY_DESC_BYTES) {
                t.odd += 1;
                break;
            }
            let geometry = geometry as *const u8;
            // SAFETY: readable for a geometry description (checked above).
            let (gtype, index_format, vertex_format, index_count, vertex_count, stride) = unsafe {
                (
                    read::<u32>(geometry, 0),
                    read::<u32>(geometry, 16),
                    read::<u32>(geometry, 20),
                    read::<u32>(geometry, 24),
                    read::<u32>(geometry, 28),
                    read::<u64>(geometry, 48),
                )
            };
            t.geometries += 1;
            if gtype == 0 {
                let primitives = if index_count > 0 { index_count / 3 } else { vertex_count / 3 };
                t.triangles += u64::from(primitives);
                *t.formats.entry((vertex_format, index_format)).or_default() += 1;
                *t.strides.entry(stride).or_default() += 1;
                if g == 0 {
                    detail = format!(
                        "first geometry: vertex format {vertex_format}, index format {index_format}, {index_count} indices, {vertex_count} vertices, stride {stride}"
                    );
                }
            } else {
                t.aabb_geometries += 1;
            }
        }
    }
    if count_it {
        with_tally(|t| t.add(&scratch));
    }
    if DESCRIBED.fetch_add(1, Relaxed) < DESCRIBE_FIRST {
        tracing::info!(
            how,
            dest = format_args!("{:#x}", h.dest),
            source = format_args!("{:#x}", h.source),
            kind = h.kind,
            flags = format_args!("{:#x}", h.flags),
            count = h.count,
            layout = h.layout,
            "ray-tracing builder: a build {detail}"
        );
    }
    true
}

type BuildFn = unsafe extern "system" fn(*mut c_void, *mut c_void, *const u8, u32, *const c_void);
type Batched2Fn = unsafe extern "system" fn(*mut c_void, *mut c_void, u32, *const u8);
type CopyFn = unsafe extern "system" fn(*mut c_void, *mut c_void, u64, u64, u32);
type RehydrateBatched2Fn = unsafe extern "system" fn(*mut c_void, *mut c_void, u32, *const u8, *const u64) -> i32;
type RehydrateBatchedFn = unsafe extern "system" fn(*mut c_void, *mut c_void, u32, *const u8) -> i32;
type PrebuildFn = unsafe extern "system" fn(*mut c_void, *const u8, *const c_void, *mut c_void);

unsafe extern "system" fn build(this: *mut c_void, list: *mut c_void, desc: *const u8, posts: u32, post: *const c_void) {
    tally_build(desc, "build", true);
    // SAFETY: the title's own method, with its arguments.
    unsafe { std::mem::transmute::<usize, BuildFn>(original(0))(this, list, desc, posts, post) }
}

/// The first batched calls: where in the array plausible build descriptions
/// start (every 8 bytes looked at, as far as the memory is readable), to
/// learn the console's item size.
static SCANNED: AtomicU64 = AtomicU64::new(0);
const SCAN_FIRST: u64 = 4;

unsafe extern "system" fn build_batched2(this: *mut c_void, list: *mut c_void, count: u32, descs: *const u8) {
    with_tally(|t| {
        t.batched2 += 1;
        t.batched2_items += u64::from(count);
    });
    if !descs.is_null() && SCANNED.fetch_add(1, Relaxed) < SCAN_FIRST {
        let span = (count as usize * 512).min(16 << 10);
        let starts: Vec<usize> = (0..span)
            .step_by(8)
            // (An address computed; `head_at` reads it only if readable.)
            .filter(|&at| head_at(descs.wrapping_add(at)).is_some())
            .collect();
        let first: Vec<String> = (0..80)
            .take_while(|i| readable(descs as usize + 4 * i, 4))
            // SAFETY: readable (checked just before).
            .map(|i| format!("{:08x}", unsafe { read::<u32>(descs, 4 * i) }))
            .collect();
        tracing::info!(count, starts = ?starts, first = first.join(" "), "ray-tracing builder: a batched build (console form): where build descriptions start");
    }
    if !descs.is_null() {
        for i in 0..count as usize {
            // (An address computed; read only if readable.)
            if !tally_build(descs.wrapping_add(BATCHED2_ITEM_BYTES * i), "batched", true) {
                with_tally(|t| t.odd += 1);
                break;
            }
        }
    }
    // SAFETY: the title's own method, with its arguments.
    unsafe { std::mem::transmute::<usize, Batched2Fn>(original(1))(this, list, count, descs) }
}

unsafe extern "system" fn copy(this: *mut c_void, list: *mut c_void, dest: u64, source: u64, mode: u32) {
    with_tally(|t| *t.copies.entry(mode).or_default() += 1);
    // SAFETY: the title's own method, with its arguments.
    unsafe { std::mem::transmute::<usize, CopyFn>(original(2))(this, list, dest, source, mode) }
}

/// Counts `count` build descriptions of a rehydration.
///
/// # Safety
/// `descs` must hold `count` descriptions, as the title passes them.
unsafe fn tally_rehydrate(count: u32, descs: *const u8) {
    with_tally(|t| {
        t.rehydrate_calls += 1;
        t.rehydrated += u64::from(count);
    });
    if DESCRIBED.load(Relaxed) < DESCRIBE_FIRST && !descs.is_null() {
        // The first description of the batch, described alone (rehydrated
        // structures are counted above, not as builds).
        for i in 0..(count as usize).min(2) {
            // (An address computed; read only if readable.)
            tally_build(descs.wrapping_add(BUILD_DESC_BYTES * i), "rehydrate", false);
        }
    }
}

unsafe extern "system" fn rehydrate_batched2(this: *mut c_void, list: *mut c_void, count: u32, descs: *const u8, sizes: *const u64) -> i32 {
    // SAFETY: as the title passes them.
    unsafe { tally_rehydrate(count, descs) };
    // SAFETY: the title's own method, with its arguments.
    unsafe { std::mem::transmute::<usize, RehydrateBatched2Fn>(original(3))(this, list, count, descs, sizes) }
}

unsafe extern "system" fn rehydrate_batched(this: *mut c_void, list: *mut c_void, count: u32, descs: *const u8) -> i32 {
    // SAFETY: as the title passes them.
    unsafe { tally_rehydrate(count, descs) };
    // SAFETY: the title's own method, with its arguments.
    unsafe { std::mem::transmute::<usize, RehydrateBatchedFn>(original(4))(this, list, count, descs) }
}

unsafe extern "system" fn prebuild_info(this: *mut c_void, inputs: *const u8, stream: *const c_void, out: *mut c_void) {
    with_tally(|t| t.prebuild += 1);
    // SAFETY: the title's own method, with its arguments.
    unsafe { std::mem::transmute::<usize, PrebuildFn>(original(5))(this, inputs, stream, out) }
}
