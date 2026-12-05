use std::{mem::size_of, ptr};

use embree4_sys::*;

fn main() {
    unsafe {
        let device = rtcNewDevice(ptr::null());
        assert_eq!(rtcGetDeviceError(device), RTCError::NONE);

        let scene = rtcNewScene(device);
        rtcSetSceneFlags(scene, RTCSceneFlags::default());

        let geometry = rtcNewGeometry(device, RTCGeometryType::TRIANGLE);

        let vertices = rtcSetNewGeometryBuffer(
            geometry,
            RTCBufferType::VERTEX,
            0,
            RTCFormat::FLOAT3,
            3 * size_of::<f32>(),
            3,
        ) as *mut f32;
        std::slice::from_raw_parts_mut(vertices, 9).copy_from_slice(&[
            0.0, 0.0, 0.0, //
            1.0, 0.0, 0.0, //
            0.0, 1.0, 0.0,
        ]);

        let indices = rtcSetNewGeometryBuffer(
            geometry,
            RTCBufferType::INDEX,
            0,
            RTCFormat::UINT3,
            3 * size_of::<u32>(),
            1,
        ) as *mut u32;
        *indices.add(0) = 0;
        *indices.add(1) = 1;
        *indices.add(2) = 2;

        rtcCommitGeometry(geometry);
        rtcAttachGeometry(scene, geometry);
        rtcReleaseGeometry(geometry);
        rtcCommitScene(scene);

        let mut rayhit = RTCRayHit {
            ray: RTCRay::default(),
            hit: RTCHit::default(),
        };
        rayhit.ray.org_x = 0.25;
        rayhit.ray.org_y = 0.25;
        rayhit.ray.org_z = -1.0;
        rayhit.ray.dir_z = 1.0;
        rtcIntersect1(scene, &mut rayhit, ptr::null_mut());

        println!(
            "hit: geomID={} primID={} t={} u={} v={}",
            rayhit.hit.geomID, rayhit.hit.primID, rayhit.ray.tfar, rayhit.hit.u, rayhit.hit.v
        );

        let mut ray = rayhit.ray;
        ray.tfar = f32::INFINITY;
        rtcOccluded1(scene, &mut ray, ptr::null_mut());
        println!("occluded: tfar={}", ray.tfar);

        rtcReleaseScene(scene);
        rtcReleaseDevice(device);
    }
}
