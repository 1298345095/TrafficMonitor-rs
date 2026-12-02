use super::Apartment;
use windows::Win32::{
    Foundation::RPC_E_CHANGED_MODE,
    System::Com::{COINIT_APARTMENTTHREADED, COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize},
};

#[test]
fn nested_sta_guards_balance_every_success_without_releasing_the_outer_apartment() {
    std::thread::spawn(|| {
        let outer = Apartment::new().unwrap();
        let inner = Apartment::new().unwrap();
        drop(inner);
        // SAFETY: this fresh test thread owns its COM initialization and every balancing call.
        assert_eq!(
            unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) },
            RPC_E_CHANGED_MODE
        );
        drop(outer);
        // SAFETY: both STA guards are gone, so this thread may now initialize its own MTA.
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
            CoUninitialize();
        }
    })
    .join()
    .unwrap();
}

#[test]
fn an_existing_mta_is_accepted_and_left_initialized_until_its_owner_releases_it() {
    std::thread::spawn(|| {
        // SAFETY: this fresh test thread owns the successful MTA initialization below.
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap() };
        drop(Apartment::new().unwrap());
        // SAFETY: the rendering guard must not release the test thread's existing MTA reference.
        assert_eq!(
            unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) },
            RPC_E_CHANGED_MODE
        );
        // SAFETY: balance exactly the MTA reference acquired above.
        unsafe { CoUninitialize() };
        drop(Apartment::new().unwrap());
    })
    .join()
    .unwrap();
}
