// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! VA-API, the graphics chip's video units: libva's loader and a device,
//! shared by the GPU video code (the camera's MJPEG decoder, vaapi_jpeg,
//! first).
//!
//! libva is loaded when first needed (`dlopen`): nothing is linked, so a
//! machine without it just keeps the CPU's decoder and encoder.
//! `OST_VAAPI=0` turns the GPU off.
//!
//! Struct layouts follow libva 2.x's va.h.

use std::ffi::{CStr, c_int, c_uint, c_void};
use std::ptr::NonNull;

pub(super) type Display = *mut c_void;
pub(super) type Status = c_int;
pub(super) const OK: Status = 0;

pub(super) const ATTRIB_RT_FORMAT: c_int = 0;
pub(super) const RT_YUV420: c_uint = 0x01;
pub(super) const PROGRESSIVE: c_int = 1;

pub(super) const fn fourcc(s: &[u8; 4]) -> u32 {
    u32::from_le_bytes(*s)
}

#[repr(C)]
pub(super) struct ConfigAttrib {
    pub kind: c_int,
    pub value: u32,
}

#[repr(C)]
#[derive(Default)]
pub(super) struct ImageFormat {
    pub fourcc: u32,
    pub byte_order: u32,
    pub bits_per_pixel: u32,
    pub depth: u32,
    pub masks: [u32; 4],
    pub reserved: [u32; 4],
}

#[repr(C)]
#[derive(Default)]
pub(super) struct Image {
    pub id: u32,
    pub format: ImageFormat,
    pub buf: u32,
    pub width: u16,
    pub height: u16,
    pub data_size: u32,
    pub num_planes: u32,
    pub pitches: [u32; 3],
    pub offsets: [u32; 3],
    pub palette_entries: i32,
    pub entry_bytes: i32,
    pub component_order: [i8; 4],
    pub reserved: [u32; 4],
}

/// The libva functions used, from libva.so.2 and libva-drm.so.2. Private:
/// the `Device` methods below are the only callers.
#[derive(Clone, Copy)]
struct Va {
    get_display_drm: unsafe extern "C" fn(c_int) -> Display,
    initialize: unsafe extern "C" fn(Display, *mut c_int, *mut c_int) -> Status,
    terminate: unsafe extern "C" fn(Display) -> Status,
    create_config:
        unsafe extern "C" fn(Display, c_int, c_int, *mut ConfigAttrib, c_int, *mut u32) -> Status,
    destroy_config: unsafe extern "C" fn(Display, u32) -> Status,
    create_surfaces: unsafe extern "C" fn(
        Display,
        c_uint,
        c_uint,
        c_uint,
        *mut u32,
        c_uint,
        *mut c_void,
        c_uint,
    ) -> Status,
    destroy_surfaces: unsafe extern "C" fn(Display, *mut u32, c_int) -> Status,
    create_context: unsafe extern "C" fn(
        Display,
        u32,
        c_int,
        c_int,
        c_int,
        *mut u32,
        c_int,
        *mut u32,
    ) -> Status,
    destroy_context: unsafe extern "C" fn(Display, u32) -> Status,
    create_buffer:
        unsafe extern "C" fn(Display, u32, c_int, c_uint, c_uint, *mut c_void, *mut u32) -> Status,
    destroy_buffer: unsafe extern "C" fn(Display, u32) -> Status,
    begin_picture: unsafe extern "C" fn(Display, u32, u32) -> Status,
    render_picture: unsafe extern "C" fn(Display, u32, *mut u32, c_int) -> Status,
    end_picture: unsafe extern "C" fn(Display, u32) -> Status,
    sync_surface: unsafe extern "C" fn(Display, u32) -> Status,
    derive_image: unsafe extern "C" fn(Display, u32, *mut Image) -> Status,
    destroy_image: unsafe extern "C" fn(Display, u32) -> Status,
    map_buffer: unsafe extern "C" fn(Display, u32, *mut *mut c_void) -> Status,
    unmap_buffer: unsafe extern "C" fn(Display, u32) -> Status,
}

impl Va {
    fn load() -> Option<Va> {
        fn open(name: &CStr) -> Option<*mut c_void> {
            // SAFETY: a NUL-terminated name; loading libva runs no code of
            // ours (its initialisers are libva's own).
            let h = unsafe { libc::dlopen(name.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
            (!h.is_null()).then_some(h)
        }
        /// The symbol as a function pointer of type `T`.
        ///
        /// # Safety
        /// `T` must be the function pointer type of that symbol.
        unsafe fn sym<T: Copy>(lib: *mut c_void, name: &CStr) -> Option<T> {
            debug_assert_eq!(
                std::mem::size_of::<T>(),
                std::mem::size_of::<*mut c_void>(),
                "a symbol is cast to a function pointer"
            );
            // SAFETY: lib is a handle from dlopen; name is NUL-terminated.
            let p = unsafe { libc::dlsym(lib, name.as_ptr()) };
            // SAFETY: the caller's promise: T is this symbol's type, and
            // a function pointer is pointer-sized.
            (!p.is_null()).then(|| unsafe { std::mem::transmute_copy::<*mut c_void, T>(&p) })
        }
        // The libraries stay loaded for the process's life.
        let va = open(c"libva.so.2")?;
        let drm = open(c"libva-drm.so.2")?;
        // SAFETY: each field's type is the signature va.h and va_drm.h
        // declare for that function.
        unsafe {
            Some(Va {
                get_display_drm: sym(drm, c"vaGetDisplayDRM")?,
                initialize: sym(va, c"vaInitialize")?,
                terminate: sym(va, c"vaTerminate")?,
                create_config: sym(va, c"vaCreateConfig")?,
                destroy_config: sym(va, c"vaDestroyConfig")?,
                create_surfaces: sym(va, c"vaCreateSurfaces")?,
                destroy_surfaces: sym(va, c"vaDestroySurfaces")?,
                create_context: sym(va, c"vaCreateContext")?,
                destroy_context: sym(va, c"vaDestroyContext")?,
                create_buffer: sym(va, c"vaCreateBuffer")?,
                destroy_buffer: sym(va, c"vaDestroyBuffer")?,
                begin_picture: sym(va, c"vaBeginPicture")?,
                render_picture: sym(va, c"vaRenderPicture")?,
                end_picture: sym(va, c"vaEndPicture")?,
                sync_surface: sym(va, c"vaSyncSurface")?,
                derive_image: sym(va, c"vaDeriveImage")?,
                destroy_image: sym(va, c"vaDestroyImage")?,
                map_buffer: sym(va, c"vaMapBuffer")?,
                unmap_buffer: sym(va, c"vaUnmapBuffer")?,
            })
        }
    }
}

/// An image `vaDeriveImage` made over a surface, to be mapped with
/// [`Device::with_mapped`] and given back with [`Device::destroy_image`].
/// Only `derive_image` makes one, so its ids and `data_size` are libva's.
pub(super) struct Derived(Image);

impl std::ops::Deref for Derived {
    type Target = Image;
    fn deref(&self) -> &Image {
        &self.0
    }
}

/// An initialised VA display on a render node, terminated (and the node
/// closed) when dropped.
///
/// This file is the only place that calls libva: the methods are safe
/// wrappers that take ids made on this device, slices and references, and
/// keep every raw pointer inside.
pub(super) struct Device {
    va: Va,
    display: Display,
    fd: c_int,
}

/// A libva call on a device's display, for this file's wrappers only.
macro_rules! call {
    ($d:expr, $f:ident $(, $a:expr)* $(,)?) => {{
        let d: &Device = &$d;
        // SAFETY: `d.display` was set up by vaInitialize and stays valid
        // until the Device's Drop terminates it; the function has the
        // signature va.h declares; ids passed were made on this display
        // (the wrappers take them from earlier wrappers' results), and
        // pointers passed point at values that outlive the call.
        unsafe { (d.va.$f)(d.display $(, $a)*) }
    }};
}

impl Device {
    /// The first render device whose driver initialises and that `fits`
    /// (has the decoder or encoder wanted). None when VA-API is turned off
    /// (`OST_VAAPI=0`), missing, or no device fits.
    pub fn open(fits: impl Fn(&Device) -> bool) -> Option<Device> {
        if std::env::var("OST_VAAPI").is_ok_and(|v| v == "0") {
            return None;
        }
        let va = Va::load()?;
        (128..136).find_map(|n| {
            let path = format!("/dev/dri/renderD{n}\0");
            // SAFETY: `path` is NUL-terminated and lives across the call.
            let fd = unsafe { libc::open(path.as_ptr().cast(), libc::O_RDWR | libc::O_CLOEXEC) };
            if fd < 0 {
                return None;
            }
            // SAFETY: fd is an open DRM render node; libva only reads it.
            let display = unsafe { (va.get_display_drm)(fd) };
            let (mut major, mut minor) = (0, 0);
            // SAFETY: display is non-null (checked first) and came from
            // vaGetDisplayDRM; the out-pointers are locals.
            let up = !display.is_null()
                && unsafe { (va.initialize)(display, &mut major, &mut minor) } == OK;
            if !up {
                if !display.is_null() {
                    // SAFETY: a display from vaGetDisplayDRM is released
                    // with vaTerminate, also when vaInitialize failed; it
                    // is not used again.
                    unsafe { (va.terminate)(display) };
                }
                // SAFETY: fd is ours and nothing else holds it.
                unsafe { libc::close(fd) };
                return None;
            }
            // (Dropped, it terminates the display and closes the device.)
            let d = Device { va, display, fd };
            fits(&d).then_some(d)
        })
    }

    /// A config for `profile` at `entrypoint` with these attributes.
    pub fn config(
        &self,
        profile: c_int,
        entrypoint: c_int,
        attribs: &mut [ConfigAttrib],
    ) -> Option<u32> {
        let mut config = 0;
        let s = call!(
            self,
            create_config,
            profile,
            entrypoint,
            attribs.as_mut_ptr(),
            attribs.len() as c_int,
            &mut config
        );
        (s == OK).then_some(config)
    }

    pub fn destroy_config(&self, config: u32) {
        call!(self, destroy_config, config);
    }

    /// One `w` x `h` surface of render-target format `rt`.
    pub fn create_surface(&self, rt: c_uint, w: u16, h: u16) -> Option<u32> {
        let [surface] = self.create_surfaces::<1>(rt, c_uint::from(w), c_uint::from(h))?;
        Some(surface)
    }

    /// `N` surfaces of `w` x `h`, render-target format `rt`, made together.
    pub fn create_surfaces<const N: usize>(
        &self,
        rt: c_uint,
        w: c_uint,
        h: c_uint,
    ) -> Option<[u32; N]> {
        self.create_surface_list(rt, w, h, N)?.try_into().ok()
    }

    /// `n` surfaces of `w` x `h`, render-target format `rt`, made together.
    pub fn create_surface_list(
        &self,
        rt: c_uint,
        w: c_uint,
        h: c_uint,
        n: usize,
    ) -> Option<Vec<u32>> {
        let mut surfaces = vec![0; n];
        let s = call!(
            self,
            create_surfaces,
            rt,
            w,
            h,
            surfaces.as_mut_ptr(),
            n as c_uint,
            std::ptr::null_mut(),
            0
        );
        (s == OK).then_some(surfaces)
    }

    pub fn destroy_surface(&self, surface: u32) {
        self.destroy_surfaces(&[surface]);
    }

    pub fn destroy_surfaces(&self, surfaces: &[u32]) {
        let mut surfaces = surfaces.to_vec();
        call!(
            self,
            destroy_surfaces,
            surfaces.as_mut_ptr(),
            surfaces.len() as c_int
        );
    }

    /// A progressive-frame context on `config` that renders to `surface`.
    pub fn create_context(&self, config: u32, w: u16, h: u16, surface: u32) -> Option<u32> {
        self.create_context_over(config, c_uint::from(w), c_uint::from(h), &[surface])
    }

    /// A progressive-frame context on `config` that renders to `surfaces`.
    pub fn create_context_over(
        &self,
        config: u32,
        w: c_uint,
        h: c_uint,
        surfaces: &[u32],
    ) -> Option<u32> {
        let mut surfaces = surfaces.to_vec();
        let mut context = 0;
        let s = call!(
            self,
            create_context,
            config,
            w as c_int,
            h as c_int,
            PROGRESSIVE,
            surfaces.as_mut_ptr(),
            surfaces.len() as c_int,
            &mut context
        );
        (s == OK).then_some(context)
    }

    pub fn destroy_context(&self, context: u32) {
        call!(self, destroy_context, context);
    }

    /// A parameter buffer holding a copy of `data` (`T` is one of va.h's
    /// plain `repr(C)` parameter structs).
    pub fn buffer<T>(&self, context: u32, kind: c_int, data: &T) -> Option<u32> {
        let ptr = std::ptr::from_ref(data).cast_mut().cast();
        self.create_buffer(context, kind, std::mem::size_of::<T>(), ptr)
    }

    /// A buffer holding a copy of `data`.
    pub fn bytes(&self, context: u32, kind: c_int, data: &[u8]) -> Option<u32> {
        let ptr = data.as_ptr().cast_mut().cast();
        self.create_buffer(context, kind, data.len(), ptr)
    }

    /// An empty buffer of `len` bytes, for the driver to fill (the coded
    /// stream of an encoder).
    pub fn alloc(&self, context: u32, kind: c_int, len: usize) -> Option<u32> {
        self.create_buffer(context, kind, len, std::ptr::null_mut())
    }

    /// `ptr` is at `len` readable bytes, or null (an empty buffer) (the callers' slice or struct).
    fn create_buffer(
        &self,
        context: u32,
        kind: c_int,
        len: usize,
        ptr: *mut c_void,
    ) -> Option<u32> {
        let mut id = 0;
        // (libva copies the bytes and never writes through `ptr` for the
        // buffer types used; it is non-const in the C signature only.)
        let s = call!(
            self,
            create_buffer,
            context,
            kind,
            len as c_uint,
            1,
            ptr,
            &mut id
        );
        (s == OK).then_some(id)
    }

    pub fn destroy_buffer(&self, buffer: u32) {
        call!(self, destroy_buffer, buffer);
    }

    pub fn begin_picture(&self, context: u32, surface: u32) -> bool {
        call!(self, begin_picture, context, surface) == OK
    }

    /// Hands libva these buffers for the picture begun on `context`.
    pub fn render(&self, context: u32, buffers: &mut [u32]) -> bool {
        call!(
            self,
            render_picture,
            context,
            buffers.as_mut_ptr(),
            buffers.len() as c_int
        ) == OK
    }

    pub fn end_picture(&self, context: u32) -> bool {
        call!(self, end_picture, context) == OK
    }

    /// Waits until the surface's picture is decoded.
    pub fn sync(&self, surface: u32) -> bool {
        call!(self, sync_surface, surface) == OK
    }

    /// An image over the surface's pixels.
    pub fn derive_image(&self, surface: u32) -> Option<Derived> {
        let mut image = Image::default();
        (call!(self, derive_image, surface, &mut image) == OK).then_some(Derived(image))
    }

    pub fn destroy_image(&self, image: Derived) {
        call!(self, destroy_image, image.0.id);
    }

    /// Runs `f` on the image's bytes, mapped for the call.
    pub fn with_mapped<R>(&self, image: &Derived, f: impl FnOnce(&[u8]) -> R) -> Option<R> {
        let mut ptr: *mut c_void = std::ptr::null_mut();
        if call!(self, map_buffer, image.0.buf, &mut ptr) != OK {
            return None;
        }
        let r = if ptr.is_null() {
            None
        } else {
            let len = image.0.data_size as usize;
            // SAFETY: a mapped image buffer is data_size readable bytes
            // (libva's own count, from vaDeriveImage) until it is
            // unmapped, below, after `f` (and so every use of `data`) has
            // returned; `f` can't keep the slice.
            let data = unsafe { std::slice::from_raw_parts(ptr.cast::<u8>(), len) };
            Some(f(data))
        };
        call!(self, unmap_buffer, image.0.buf);
        r
    }
}

impl Device {
    /// Runs `f` on the image's bytes, mapped writable for the call.
    pub fn with_mapped_mut<R>(&self, image: &Derived, f: impl FnOnce(&mut [u8]) -> R) -> Option<R> {
        let mut ptr: *mut c_void = std::ptr::null_mut();
        if call!(self, map_buffer, image.0.buf, &mut ptr) != OK {
            return None;
        }
        let r = if ptr.is_null() {
            None
        } else {
            let len = image.0.data_size as usize;
            // SAFETY: a mapped image buffer is data_size writable bytes
            // (libva's own count, from vaDeriveImage) until it is
            // unmapped, below, after `f` (and so every use of `data`) has
            // returned; `f` can't keep the slice, and nothing else
            // touches the mapping meanwhile.
            let data = unsafe { std::slice::from_raw_parts_mut(ptr.cast::<u8>(), len) };
            Some(f(data))
        };
        call!(self, unmap_buffer, image.0.buf);
        r
    }

    /// The bytes an encoder wrote into a coded buffer (`max` bytes long at
    /// most, what the buffer was made with), the segments joined. None
    /// when the buffer won't map, a segment overflowed (the frame didn't
    /// fit) or is flagged as a bad bitstream, the segments add up to more
    /// than `max`, or there are more than MAX_SEGMENTS of them (a driver
    /// fault, a cycle in the list).
    pub fn read_coded(&self, buffer: u32, max: usize) -> Option<Vec<u8>> {
        let mut seg: *mut c_void = std::ptr::null_mut();
        if call!(self, map_buffer, buffer, &mut seg) != OK {
            return None;
        }
        let r = match NonNull::new(seg.cast::<CodedSegment>()) {
            // SAFETY: the buffer is mapped, so `first` is the head of its
            // segment list, which is valid until the unmap below.
            Some(first) => unsafe { join_segments(first, max) },
            None => None,
        };
        call!(self, unmap_buffer, buffer);
        r
    }
}

/// libva's `VACodedBufferSegment`.
#[repr(C)]
pub(super) struct CodedSegment {
    size: u32,
    bit_offset: u32,
    status: u32,
    reserved: u32,
    buf: *mut c_void,
    next: *mut c_void,
    va_reserved: [u32; 4],
}

/// A coded segment's slice overflow bits (va.h's
/// VA_CODED_BUF_STATUS_SLICE_OVERFLOW_MASK): the frame didn't fit.
const CODED_SLICE_OVERFLOW: u32 = 0xF00;

/// A coded segment the driver flags as not a valid bitstream
/// (VA_CODED_BUF_STATUS_BAD_BITSTREAM).
const CODED_BAD_BITSTREAM: u32 = 0x8000;

/// The most segments a coded buffer's list may have. Drivers use one; the
/// limit keeps a cycle of empty segments from looping for ever.
const MAX_SEGMENTS: usize = 64;

/// The segments' bytes, joined.
///
/// # Safety
/// `first` heads a mapped coded buffer's segment list: each segment points
/// at `size` readable bytes (`buf`, or null) and at the next segment (or
/// null), all valid for the call.
unsafe fn join_segments(first: NonNull<CodedSegment>, max: usize) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut next = Some(first);
    let mut seen = 0;
    while let Some(p) = next {
        seen += 1;
        if seen > MAX_SEGMENTS {
            return None;
        }
        // SAFETY: the caller's promise; `p` is not null.
        let s = unsafe { p.as_ref() };
        if s.status & (CODED_SLICE_OVERFLOW | CODED_BAD_BITSTREAM) != 0
            || out.len().saturating_add(s.size as usize) > max
        {
            return None;
        }
        if !s.buf.is_null() {
            // SAFETY: the caller's promise; `buf` is not null.
            out.extend_from_slice(unsafe {
                std::slice::from_raw_parts(s.buf.cast::<u8>(), s.size as usize)
            });
        }
        next = NonNull::new(s.next.cast::<CodedSegment>());
    }
    Some(out)
}

/// A struct whose all-zero bytes are a valid value: `#[repr(C)]`, made of
/// integers and arrays of them (and of other such structs). Only
/// [`plain_struct!`] and the impls below make one, so a parameter struct
/// is zeroed without `unsafe` at its use.
///
/// # Safety
/// Only for such types: all zeroes must be a valid value.
pub(super) unsafe trait Plain: Sized {
    fn zeroed() -> Self {
        // SAFETY: the trait's promise: every field is an integer, an
        // array or a struct of them, for which all zeroes is a value.
        unsafe { std::mem::zeroed() }
    }
}

// SAFETY: integers.
unsafe impl Plain for u8 {}
// SAFETY: integers.
unsafe impl Plain for u16 {}
// SAFETY: integers.
unsafe impl Plain for u32 {}
// SAFETY: integers.
unsafe impl Plain for i8 {}
// SAFETY: integers.
unsafe impl Plain for i16 {}
// SAFETY: integers.
unsafe impl Plain for i32 {}
// SAFETY: an array of values for which zero is valid.
unsafe impl<T: Plain, const N: usize> Plain for [T; N] {}

/// Defines `#[repr(C)]` structs of integers, arrays and other such structs
/// as [`Plain`]: a field of any other type fails to compile.
macro_rules! plain_struct {
    ($($(#[$m:meta])* struct $name:ident { $($(#[$fm:meta])* $f:ident: $t:ty),* $(,)? })*) => {$(
        #[repr(C)]
        $(#[$m])*
        struct $name { $($(#[$fm])* $f: $t),* }
        // SAFETY: repr(C), and each field's type is `Plain` (checked by
        // the function below, which fails to compile otherwise).
        unsafe impl $crate::calling::vaapi::Plain for $name {}
        const _: () = {
            fn fields_are_plain<T: $crate::calling::vaapi::Plain>() {}
            #[allow(dead_code)]
            fn check() { $(fields_are_plain::<$t>();)* }
        };
    )*};
}
pub(super) use plain_struct;

impl Drop for Device {
    fn drop(&mut self) {
        call!(self, terminate);
        // SAFETY: fd is the device this display opened, closed only here.
        unsafe { libc::close(self.fd) };
    }
}

// SAFETY: libva serialises calls on a display itself, and a Device is
// used by its one owner (a camera or send thread) at a time; moving it
// to another thread changes nothing libva relies on.
unsafe impl Send for Device {}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {
    use super::*;

    fn segment(data: &[u8], status: u32) -> CodedSegment {
        CodedSegment {
            size: data.len() as u32,
            bit_offset: 0,
            status,
            reserved: 0,
            buf: data.as_ptr() as *mut c_void,
            next: std::ptr::null_mut(),
            va_reserved: [0; 4],
        }
    }

    /// The bytes of the list headed by `segs[0]`, each linked to the next.
    fn join(segs: &mut [CodedSegment], max: usize) -> Option<Vec<u8>> {
        for i in 1..segs.len() {
            let next = &mut segs[i] as *mut CodedSegment;
            segs[i - 1].next = next.cast();
        }
        let first = NonNull::from(&mut segs[0]);
        // SAFETY: each segment points at its `size` bytes, which outlive
        // the call, and at the next one (or null), all in `segs`.
        unsafe { join_segments(first, max) }
    }

    #[test]
    fn segments_are_joined_in_order() {
        let mut segs = [segment(b"ab", 0), segment(b"", 0), segment(b"cde", 0)];
        assert_eq!(join(&mut segs, 16).as_deref(), Some(&b"abcde"[..]));
        let mut segs = [segment(b"abc", 0), segment(b"def", 0)];
        assert_eq!(join(&mut segs, 5), None);
    }

    #[test]
    fn a_cycle_of_empty_segments_ends() {
        let mut segs = [segment(b"", 0), segment(b"", 0)];
        let a = &mut segs[0] as *mut CodedSegment;
        let b = &mut segs[1] as *mut CodedSegment;
        segs[0].next = b.cast();
        segs[1].next = a.cast();
        let first = NonNull::from(&mut segs[0]);
        // SAFETY: both segments are empty and valid, and link to each
        // other; the walk stops at MAX_SEGMENTS.
        assert_eq!(unsafe { join_segments(first, 16) }, None);
    }

    #[test]
    fn a_long_list_is_cut_off_but_a_short_one_isnt() {
        let mut segs: Vec<_> = (0..MAX_SEGMENTS).map(|_| segment(b"x", 0)).collect();
        assert_eq!(join(&mut segs, 1024).map(|v| v.len()), Some(MAX_SEGMENTS));
        let mut segs: Vec<_> = (0..=MAX_SEGMENTS).map(|_| segment(b"x", 0)).collect();
        assert_eq!(join(&mut segs, 1024), None);
    }

    #[test]
    fn overflowing_and_bad_segments_are_refused() {
        let mut segs = [segment(b"ab", 0)];
        assert!(join(&mut segs, 16).is_some());
        let mut segs = [segment(b"ab", CODED_SLICE_OVERFLOW)];
        assert_eq!(join(&mut segs, 16), None);
        let mut segs = [segment(b"ab", 0), segment(b"cd", CODED_BAD_BITSTREAM)];
        assert_eq!(join(&mut segs, 16), None);
        let mut segs = [segment(b"ab", 0x0001)];
        assert!(join(&mut segs, 16).is_some());
    }
}
