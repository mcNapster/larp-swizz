//! The mapped title image, as the prompt hook reads and writes it: an
//! address checked to be code of one of its sections, and an 8-byte pointer
//! slot read and written in place.

use windows_sys::Win32::System::Memory::{PAGE_PROTECTION_FLAGS, PAGE_READWRITE, VirtualProtect};

/// A section that holds code (`IMAGE_SCN_MEM_EXECUTE`).
const EXECUTE: u32 = 0x2000_0000;

/// Why an offset was refused.
#[derive(Debug)]
pub enum SlotError {
    /// The offset does not lie in a section that holds code.
    NotCode(u32),
    /// The offset does not lie in the image.
    OutOfImage(u32),
    /// The page's protection could not be changed.
    Protect(u32),
}

impl std::fmt::Display for SlotError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotCode(rva) => write!(f, "{rva:#x} is not in a code section"),
            Self::OutOfImage(rva) => write!(f, "{rva:#x} is outside the image"),
            Self::Protect(rva) => write!(f, "the page at {rva:#x} could not be made writable"),
        }
    }
}

impl std::error::Error for SlotError {}

/// The title's image, mapped at `base`.
pub struct LoadedImage {
    base: usize,
}

impl LoadedImage {
    /// # Safety
    ///
    /// `base` is the base of a mapped PE image whose headers are readable.
    pub unsafe fn at(base: usize) -> Self {
        Self { base }
    }

    pub fn base(&self) -> usize {
        self.base
    }

    /// The image's sections: (start, size, characteristics).
    fn sections(&self) -> Vec<(u32, u32, u32)> {
        let b = self.base as *const u8;
        // SAFETY: the headers of a mapped image, per `at`.
        unsafe {
            let nt = b.add(b.add(0x3c).cast::<u32>().read_unaligned() as usize);
            let count = nt.add(6).cast::<u16>().read_unaligned() as usize;
            let optional = nt.add(20).cast::<u16>().read_unaligned() as usize;
            let first = nt.add(24 + optional);
            (0..count)
                .map(|i| {
                    let s = first.add(i * 40);
                    (
                        s.add(12).cast::<u32>().read_unaligned(),
                        s.add(8).cast::<u32>().read_unaligned(),
                        s.add(36).cast::<u32>().read_unaligned(),
                    )
                })
                .collect()
        }
    }

    fn image_size(&self) -> u32 {
        let b = self.base as *const u8;
        // SAFETY: as in `sections`; SizeOfImage is at +56 of the optional header.
        unsafe {
            let nt = b.add(b.add(0x3c).cast::<u32>().read_unaligned() as usize);
            nt.add(24 + 56).cast::<u32>().read_unaligned()
        }
    }

    /// The address of `rva`, when it lies in a section that holds code.
    pub fn code_address(&self, rva: u32) -> Result<usize, SlotError> {
        self.sections()
            .iter()
            .any(|&(start, size, flags)| flags & EXECUTE != 0 && rva >= start && rva - start < size)
            .then(|| self.base + rva as usize)
            .ok_or(SlotError::NotCode(rva))
    }

    fn slot(&self, rva: u32) -> Result<*mut usize, SlotError> {
        if rva.checked_add(8).is_none_or(|end| end > self.image_size()) {
            return Err(SlotError::OutOfImage(rva));
        }
        Ok((self.base + rva as usize) as *mut usize)
    }

    /// # Safety
    ///
    /// No other thread writes the slot.
    pub unsafe fn read_pointer(&self, rva: u32) -> Result<usize, SlotError> {
        // SAFETY: inside the mapped image, per `slot`.
        Ok(unsafe { self.slot(rva)?.read_unaligned() })
    }

    /// # Safety
    ///
    /// No other thread reads or writes the slot.
    pub unsafe fn write_pointer(&self, rva: u32, pointer: usize) -> Result<(), SlotError> {
        let at = self.slot(rva)?;
        let mut old: PAGE_PROTECTION_FLAGS = 0;
        // SAFETY: the 8 bytes lie in the mapped image.
        unsafe {
            if VirtualProtect(at.cast(), 8, PAGE_READWRITE, &mut old) == 0 {
                return Err(SlotError::Protect(rva));
            }
            at.write_unaligned(pointer);
            VirtualProtect(at.cast(), 8, old, &mut old);
        }
        Ok(())
    }
}
