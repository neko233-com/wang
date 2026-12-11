#[repr(C)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

#[link(name = "d3d12")]
extern "system" {
    fn D3D12CreateDevice(
        adapter: *mut core::ffi::c_void,
        level: i32,
        riid: *const Guid,
        ppv: *mut *mut core::ffi::c_void,
    ) -> i32;
}

fn main() {
    let iid = Guid {
        data1: 0x189819f1,
        data2: 0x1db6,
        data3: 0x4b57,
        data4: [0xbe, 0x54, 0x18, 0x21, 0x33, 0x9b, 0x85, 0xf7],
    };
    let mut device: *mut core::ffi::c_void = core::ptr::null_mut();
    let hr = unsafe {
        D3D12CreateDevice(
            core::ptr::null_mut(),
            0xb000,
            &iid,
            &mut device,
        )
    };
    if hr >= 0 {
        println!("device=ok");
    } else {
        println!("device=fail hr={:#010x}", hr as u32);
    }
}
