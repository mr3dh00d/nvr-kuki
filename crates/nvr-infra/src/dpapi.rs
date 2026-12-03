//! Protección de contraseñas con DPAPI de Windows (`CryptProtectData`/`CryptUnprotectData`).
//!
//! Solo existe en Windows; se valida con el quickstart (escenario 6), no en Docker/Linux.

use std::ptr::{null, null_mut};

use nvr_domain::ports::{SecretError, SecretProtector};
use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::Security::Cryptography::{
    CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
};

/// Cifra con la clave del usuario de Windows: no hay clave que administrar.
#[derive(Debug, Default)]
pub struct DpapiProtector;

impl DpapiProtector {
    pub fn new() -> Self {
        DpapiProtector
    }
}

impl SecretProtector for DpapiProtector {
    fn protect(&self, plain: &[u8]) -> Result<Vec<u8>, SecretError> {
        transform(plain, true)
    }

    fn unprotect(&self, blob: &[u8]) -> Result<Vec<u8>, SecretError> {
        transform(blob, false)
    }
}

fn transform(input: &[u8], protect: bool) -> Result<Vec<u8>, SecretError> {
    let input_blob = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(input.len()).map_err(|_| SecretError)?,
        pbData: input.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: null_mut(),
    };
    // SAFETY: los blobs apuntan a memoria válida durante la llamada; la salida la asigna
    // DPAPI y se libera con `LocalFree` tras copiarla.
    let ok = unsafe {
        if protect {
            CryptProtectData(
                &input_blob,
                null(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        } else {
            CryptUnprotectData(
                &input_blob,
                null_mut(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        }
    };
    if ok == 0 || output.pbData.is_null() {
        return Err(SecretError);
    }
    // SAFETY: `pbData` apunta a `cbData` bytes asignados por DPAPI.
    let bytes =
        unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec() };
    // SAFETY: el bloque lo asignó DPAPI con `LocalAlloc`.
    unsafe { LocalFree(output.pbData as _) };
    Ok(bytes)
}
