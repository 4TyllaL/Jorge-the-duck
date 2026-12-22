//! Instância única: um mutex nomeado na sessão do usuário.

use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE};
use windows_sys::Win32::System::Threading::CreateMutexW;

use crate::win::w;

/// Nome de antes de o produto se chamar Jorge, mantido de propósito: a versão
/// antiga e esta não podem rodar juntas.
pub const INSTANCE_NAME: &str = "Local\\DuckDebuggingSingleInstance";

#[derive(Debug)]
pub enum Instance {
    /// Somos os únicos; o nome fica ocupado enquanto isto viver.
    Only(InstanceLock),
    AlreadyRunning,
    /// O Windows recusou o mutex (código de `GetLastError`).
    Failed(u32),
}

#[derive(Debug)]
pub struct InstanceLock(HANDLE);

impl Drop for InstanceLock {
    fn drop(&mut self) {
        // Ninguém toma posse do mutex: fechar o handle libera o nome.
        unsafe { CloseHandle(self.0) };
    }
}

pub fn acquire(name: &str) -> Instance {
    let name = w(name);
    unsafe {
        let handle = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        // Lido já: qualquer outra chamada trocaria o código.
        let error = GetLastError();
        if handle.is_null() {
            return Instance::Failed(error);
        }
        let lock = InstanceLock(handle);
        if error == ERROR_ALREADY_EXISTS {
            // `lock` sai de escopo e fecha o handle.
            return Instance::AlreadyRunning;
        }
        Instance::Only(lock)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::System::Threading::CreateEventW;

    fn name(tag: &str) -> String {
        format!("Local\\JorgeTeste-{}-{tag}", std::process::id())
    }

    #[test]
    fn only_one_holder_until_it_is_dropped() {
        let first = acquire(&name("um"));
        assert!(matches!(first, Instance::Only(_)), "{first:?}");
        assert!(matches!(acquire(&name("um")), Instance::AlreadyRunning));
        drop(first);
        assert!(matches!(acquire(&name("um")), Instance::Only(_)));
    }

    #[test]
    fn a_name_taken_by_another_kind_of_object_is_reported() {
        let taken = w(&name("evento"));
        let event = unsafe { CreateEventW(std::ptr::null(), 0, 0, taken.as_ptr()) };
        assert!(!event.is_null());
        let result = acquire(&name("evento"));
        assert!(
            matches!(result, Instance::Failed(code) if code != 0),
            "{result:?}"
        );
        unsafe { CloseHandle(event) };
    }
}
