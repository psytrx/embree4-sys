use std::{ffi::CStr, mem::size_of, ptr, sync::atomic::Ordering};

use embree4_sys::*;

fn device() -> RTCDevice {
    unsafe {
        let device = rtcNewDevice(ptr::null());
        assert!(!device.is_null(), "failed to create Embree device");
        assert_eq!(rtcGetDeviceError(device), RTCError::NONE);
        device
    }
}

/// Scene with a single triangle spanning (0,0)-(1,0)-(0,1) in the z=0 plane.
unsafe fn triangle_scene(device: RTCDevice) -> RTCScene {
    let scene = rtcNewScene(device);
    let geometry = rtcNewGeometry(device, RTCGeometryType::TRIANGLE);

    let vertices = rtcSetNewGeometryBuffer(
        geometry,
        RTCBufferType::VERTEX,
        0,
        RTCFormat::FLOAT3,
        3 * size_of::<f32>(),
        3,
    ) as *mut f32;
    std::slice::from_raw_parts_mut(vertices, 9)
        .copy_from_slice(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]);

    let indices = rtcSetNewGeometryBuffer(
        geometry,
        RTCBufferType::INDEX,
        0,
        RTCFormat::UINT3,
        3 * size_of::<u32>(),
        1,
    ) as *mut u32;
    std::slice::from_raw_parts_mut(indices, 3).copy_from_slice(&[0, 1, 2]);

    rtcCommitGeometry(geometry);
    rtcAttachGeometry(scene, geometry);
    rtcReleaseGeometry(geometry);
    rtcCommitScene(scene);

    scene
}

#[test]
fn header_tracks_expected_version() {
    let version = CStr::from_bytes_with_nul(RTC_VERSION_STRING).unwrap();
    assert_eq!(version.to_str().unwrap(), "4.5.0");
    assert_eq!(RTC_VERSION, 40500);
}

#[test]
fn struct_layout_matches_default_embree_build() {
    // Instance arrays are enabled by default since Embree 4.3, which adds
    // instPrimID to RTCHit and grows the 16-byte aligned struct by one slot.
    assert_eq!(size_of::<RTCHit>(), 48);
    assert_eq!(size_of::<RTCRayHit>(), 96);
    assert_eq!(size_of::<RTCRayQueryContext>(), 8);
    assert_eq!(size_of::<RTCPointQueryContext>(), 144);
}

#[test]
fn triangle_intersection_and_occlusion() {
    unsafe {
        let device = device();
        let scene = triangle_scene(device);

        let mut rayhit = RTCRayHit {
            ray: RTCRay::default(),
            hit: RTCHit::default(),
        };
        rayhit.ray.org_x = 0.25;
        rayhit.ray.org_y = 0.25;
        rayhit.ray.org_z = -1.0;
        rayhit.ray.dir_z = 1.0;
        rtcIntersect1(scene, &mut rayhit, ptr::null_mut());

        assert_eq!(rayhit.hit.geomID, 0);
        assert_eq!(rayhit.hit.primID, 0);
        assert!(
            (rayhit.ray.tfar - 1.0).abs() < 1e-6,
            "tfar = {}",
            rayhit.ray.tfar
        );
        assert!((rayhit.hit.u - 0.25).abs() < 1e-6, "u = {}", rayhit.hit.u);
        assert!((rayhit.hit.v - 0.25).abs() < 1e-6, "v = {}", rayhit.hit.v);

        let mut ray = rayhit.ray;
        ray.tfar = f32::INFINITY;
        rtcOccluded1(scene, &mut ray, ptr::null_mut());
        assert!(ray.tfar.is_infinite() && ray.tfar.is_sign_negative());

        // A ray pointing away must miss.
        rayhit.ray.dir_z = -1.0;
        rayhit.ray.tfar = f32::INFINITY;
        rayhit.hit.geomID = RTC_INVALID_GEOMETRY_ID;
        rtcIntersect1(scene, &mut rayhit, ptr::null_mut());
        assert_eq!(rayhit.hit.geomID, RTC_INVALID_GEOMETRY_ID);

        assert_eq!(rtcGetDeviceError(device), RTCError::NONE);
        rtcReleaseScene(scene);
        rtcReleaseDevice(device);
    }
}

static POINT_QUERY_CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

unsafe extern "C" fn point_query_callback(_args: *mut RTCPointQueryFunctionArguments) -> bool {
    POINT_QUERY_CALLS.fetch_add(1, Ordering::Relaxed);
    false
}

#[test]
fn point_query_uses_full_context() {
    unsafe {
        POINT_QUERY_CALLS.store(0, Ordering::Relaxed);

        let device = device();
        let scene = triangle_scene(device);

        let mut context = RTCPointQueryContext {
            world2inst: [[0.0; 16]; 1],
            inst2world: [[0.0; 16]; 1],
            instID: [RTC_INVALID_GEOMETRY_ID],
            instPrimID: [RTC_INVALID_GEOMETRY_ID],
            instStackSize: 0,
        };
        let mut query = RTCPointQuery {
            x: 0.25,
            y: 0.25,
            z: 0.0,
            time: 0.0,
            radius: 0.1,
        };

        rtcPointQuery(
            scene,
            &mut query,
            &mut context,
            Some(point_query_callback),
            ptr::null_mut(),
        );

        assert!(POINT_QUERY_CALLS.load(Ordering::Relaxed) > 0);
        assert_eq!(rtcGetDeviceError(device), RTCError::NONE);
        rtcReleaseScene(scene);
        rtcReleaseDevice(device);
    }
}
